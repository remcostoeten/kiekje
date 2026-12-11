use std::collections::HashMap;
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use zbus::blocking::{Connection, Proxy, proxy::Builder};
use zbus::proxy::CacheProperties;
use zbus::zvariant::{ObjectPath, OwnedObjectPath, OwnedValue, Value};

const SERVICE: &str = "org.freedesktop.secrets";
const SERVICE_PATH: &str = "/org/freedesktop/secrets";
const APPLICATION: &str = "dev.remcostoeten.Kiekje";
const PROMPT_TIMEOUT: Duration = Duration::from_secs(120);

type Secret = (OwnedObjectPath, Vec<u8>, Vec<u8>, String);

#[derive(Debug, thiserror::Error)]
pub enum SecretError {
    #[error(
        "no keyring answers on D-Bus ({0}); install or start a Secret Service such as GNOME Keyring or KWallet"
    )]
    Unavailable(zbus::Error),
    #[error("the keyring failed: {0}")]
    Dbus(#[from] zbus::Error),
    #[error("the keyring has no default collection to store the token in")]
    NoCollection,
    #[error("the keyring stayed locked")]
    Locked,
    #[error("no token is stored")]
    Missing,
    #[error("the stored token is not text")]
    NotText,
}

struct Keyring {
    connection: Connection,
    session: OwnedObjectPath,
}

impl Keyring {
    fn open() -> Result<Self, SecretError> {
        let connection = Connection::session().map_err(SecretError::Unavailable)?;
        let (_, session): (OwnedValue, OwnedObjectPath) = service(&connection)?
            .call("OpenSession", &("plain", Value::from("")))
            .map_err(SecretError::Unavailable)?;
        Ok(Self {
            connection,
            session,
        })
    }

    fn proxy(&self, path: &ObjectPath, interface: &'static str) -> Result<Proxy<'_>, SecretError> {
        Ok(Builder::new(&self.connection)
            .destination(SERVICE)?
            .path(path.to_owned())?
            .interface(interface)?
            .cache_properties(CacheProperties::No)
            .build()?)
    }

    fn search(&self, name: &str) -> Result<Vec<OwnedObjectPath>, SecretError> {
        let (mut unlocked, locked): (Vec<OwnedObjectPath>, Vec<OwnedObjectPath>) =
            service(&self.connection)?.call("SearchItems", &(attributes(name),))?;
        if !locked.is_empty() {
            unlocked.extend(self.unlock(locked)?);
        }
        Ok(unlocked)
    }

    fn unlock(&self, paths: Vec<OwnedObjectPath>) -> Result<Vec<OwnedObjectPath>, SecretError> {
        let (mut unlocked, prompt): (Vec<OwnedObjectPath>, OwnedObjectPath) =
            service(&self.connection)?.call("Unlock", &(paths,))?;
        if prompt.as_str() != "/" {
            let result = self.prompt(&prompt)?;
            let opened: Vec<OwnedObjectPath> =
                result.try_into().map_err(|_| SecretError::Locked)?;
            unlocked.extend(opened);
        }
        if unlocked.is_empty() {
            return Err(SecretError::Locked);
        }
        Ok(unlocked)
    }

    fn prompt(&self, path: &ObjectPath) -> Result<OwnedValue, SecretError> {
        let prompt = self.proxy(path, "org.freedesktop.Secret.Prompt")?;
        let mut completed = prompt.receive_signal("Completed")?;
        prompt.call_method("Prompt", &("",))?;
        let (sender, receiver) = mpsc::channel();
        thread::spawn(move || {
            if sender.send(completed.next()).is_err() {
                debug!("the keyring prompt answered after the wait ended");
            }
        });
        let message = receiver
            .recv_timeout(PROMPT_TIMEOUT)
            .map_err(|_| SecretError::Locked)?
            .ok_or(SecretError::Locked)?;
        let (dismissed, result): (bool, OwnedValue) = message.body().deserialize()?;
        if dismissed {
            return Err(SecretError::Locked);
        }
        Ok(result)
    }
}

fn service(connection: &Connection) -> Result<Proxy<'_>, zbus::Error> {
    Builder::new(connection)
        .destination(SERVICE)?
        .path(SERVICE_PATH)?
        .interface("org.freedesktop.Secret.Service")?
        .cache_properties(CacheProperties::No)
        .build()
}

fn attributes(name: &str) -> HashMap<&str, &str> {
    HashMap::from([("application", APPLICATION), ("kiekje-uploader", name)])
}

/// Reads the upload token stored for the uploader called `name`.
///
/// Blocks on D-Bus and may wait for the user to unlock the keyring, so call it off the GTK
/// main thread.
///
/// # Examples
///
/// ```ignore
/// let token = secret::read("mine")?;
/// ```
pub fn read(name: &str) -> Result<String, SecretError> {
    let keyring = Keyring::open()?;
    let items = keyring.search(name)?;
    if items.is_empty() {
        return Err(SecretError::Missing);
    }
    let secrets: HashMap<OwnedObjectPath, Secret> =
        service(&keyring.connection)?.call("GetSecrets", &(items, &keyring.session))?;
    let (_, _, value, _) = secrets.into_values().next().ok_or(SecretError::Missing)?;
    String::from_utf8(value).map_err(|_| SecretError::NotText)
}

/// Returns whether a token is stored for the uploader called `name`, without unlocking the
/// keyring.
///
/// # Examples
///
/// ```ignore
/// if !secret::exists("mine")? { println!("no token"); }
/// ```
pub fn exists(name: &str) -> Result<bool, SecretError> {
    let connection = Connection::session().map_err(SecretError::Unavailable)?;
    let (unlocked, locked): (Vec<OwnedObjectPath>, Vec<OwnedObjectPath>) = service(&connection)?
        .call("SearchItems", &(attributes(name),))
        .map_err(SecretError::Unavailable)?;
    Ok(!unlocked.is_empty() || !locked.is_empty())
}

/// Stores `token` as the upload token for the uploader called `name`, replacing an older one.
///
/// Blocks on D-Bus and may wait for the user to unlock the keyring, so call it off the GTK
/// main thread.
///
/// # Examples
///
/// ```ignore
/// secret::store("mine", "Bearer abc")?;
/// ```
pub fn store(name: &str, token: &str) -> Result<(), SecretError> {
    let keyring = Keyring::open()?;
    let service = service(&keyring.connection)?;
    let collection: OwnedObjectPath = service.call("ReadAlias", &("default",))?;
    if collection.as_str() == "/" {
        return Err(SecretError::NoCollection);
    }
    let target = keyring.proxy(&collection, "org.freedesktop.Secret.Collection")?;
    let locked: bool = target.get_property("Locked")?;
    if locked {
        keyring.unlock(vec![collection.clone()])?;
    }
    let label = format!("Kiekje upload token for {name}");
    let properties: HashMap<&str, Value> = HashMap::from([
        ("org.freedesktop.Secret.Item.Label", Value::from(label)),
        (
            "org.freedesktop.Secret.Item.Attributes",
            Value::from(attributes(name)),
        ),
    ]);
    let secret = (
        &keyring.session,
        Vec::<u8>::new(),
        token.as_bytes().to_vec(),
        "text/plain",
    );
    let (_, prompt): (OwnedObjectPath, OwnedObjectPath) =
        target.call("CreateItem", &(properties, secret, true))?;
    if prompt.as_str() != "/" {
        keyring.prompt(&prompt)?;
    }
    Ok(())
}
