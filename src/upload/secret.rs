use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use zbus::blocking::{Connection, Proxy, proxy::Builder};
use zbus::proxy::CacheProperties;
use zbus::zvariant::{
    Array, Dict, ObjectPath, OwnedValue, Signature, Structure, StructureBuilder, Value,
};

const SERVICE: &str = "org.freedesktop.secrets";
const SERVICE_PATH: &str = "/org/freedesktop/secrets";
const SERVICE_INTERFACE: &str = "org.freedesktop.Secret.Service";
const APPLICATION: &str = "dev.remcostoeten.Kiekje";
const PROMPT_TIMEOUT: Duration = Duration::from_secs(120);
const NO_PROMPT: &str = "/";

#[derive(Debug, thiserror::Error)]
pub enum SecretError {
    #[error(
        "no keyring answers on D-Bus ({0}); install or start a Secret Service such as GNOME Keyring or KWallet"
    )]
    Unavailable(zbus::Error),
    #[error("the keyring failed: {0}")]
    Dbus(#[from] zbus::Error),
    #[error("the keyring sent a reply Kiekje does not understand")]
    Reply,
    #[error("the keyring has no default collection to store the token in")]
    NoCollection,
    #[error("the keyring stayed locked")]
    Locked,
    #[error("no token is stored")]
    Missing,
    #[error("the stored token is not text")]
    NotText,
}

impl From<zbus::zvariant::Error> for SecretError {
    fn from(error: zbus::zvariant::Error) -> Self {
        Self::Dbus(error.into())
    }
}

struct Keyring {
    connection: Connection,
    session: String,
}

impl Keyring {
    fn open() -> Result<Self, SecretError> {
        let connection = Connection::session().map_err(SecretError::Unavailable)?;
        let reply = call(
            &connection,
            SERVICE_PATH,
            SERVICE_INTERFACE,
            "OpenSession",
            vec![Value::from("plain"), Value::new(Value::from(""))],
        )
        .map_err(SecretError::Unavailable)?;
        let session = reply.get(1).and_then(path).ok_or(SecretError::Reply)?;
        Ok(Self {
            connection,
            session,
        })
    }

    fn service(
        &self,
        method: &str,
        fields: Vec<Value<'static>>,
    ) -> Result<Vec<OwnedValue>, SecretError> {
        Ok(call(
            &self.connection,
            SERVICE_PATH,
            SERVICE_INTERFACE,
            method,
            fields,
        )?)
    }

    fn search(&self, name: &str, host: &str) -> Result<Vec<String>, SecretError> {
        let reply = self.service("SearchItems", vec![attributes(name, host)?])?;
        let mut unlocked = reply.first().map(paths).ok_or(SecretError::Reply)?;
        let locked = reply.get(1).map(paths).ok_or(SecretError::Reply)?;
        if !locked.is_empty() {
            unlocked.extend(self.unlock(&locked)?);
        }
        Ok(unlocked)
    }

    fn unlock(&self, items: &[String]) -> Result<Vec<String>, SecretError> {
        let reply = self.service("Unlock", vec![path_array(items)?])?;
        let mut unlocked = reply.first().map(paths).ok_or(SecretError::Reply)?;
        let prompt = reply.get(1).and_then(path).ok_or(SecretError::Reply)?;
        if prompt != NO_PROMPT {
            let result = self.prompt(&prompt)?;
            unlocked.extend(result.as_ref().map(paths).unwrap_or_default());
        }
        if unlocked.is_empty() {
            return Err(SecretError::Locked);
        }
        Ok(unlocked)
    }

    fn prompt(&self, prompt: &str) -> Result<Option<OwnedValue>, SecretError> {
        let interface = "org.freedesktop.Secret.Prompt";
        let mut completed =
            proxy(&self.connection, prompt, interface)?.receive_signal("Completed")?;
        call(
            &self.connection,
            prompt,
            interface,
            "Prompt",
            vec![Value::from("")],
        )?;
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
        let body = message.body();
        let fields = owned(body.deserialize::<Structure>()?)?;
        if matches!(
            fields.first().map(|value| &**value),
            Some(Value::Bool(true))
        ) {
            return Err(SecretError::Locked);
        }
        Ok(fields.into_iter().nth(1))
    }
}

fn proxy<'a>(
    connection: &'a Connection,
    path: &str,
    interface: &'static str,
) -> Result<Proxy<'a>, zbus::Error> {
    Builder::new(connection)
        .destination(SERVICE)?
        .path(path.to_owned())?
        .interface(interface)?
        .cache_properties(CacheProperties::No)
        .build()
}

fn call(
    connection: &Connection,
    path: &str,
    interface: &'static str,
    method: &str,
    fields: Vec<Value<'static>>,
) -> Result<Vec<OwnedValue>, zbus::Error> {
    let body = fields
        .into_iter()
        .fold(StructureBuilder::new(), StructureBuilder::append_field)
        .build()?;
    let reply = proxy(connection, path, interface)?.call_method(method, &body)?;
    let body = reply.body();
    Ok(owned(body.deserialize::<Structure>()?)?)
}

fn owned(structure: Structure) -> Result<Vec<OwnedValue>, zbus::zvariant::Error> {
    structure
        .into_fields()
        .into_iter()
        .map(|value| value.try_into_owned())
        .collect()
}

fn unwrap<'a>(value: &'a Value<'a>) -> &'a Value<'a> {
    match value {
        Value::Value(inner) => inner,
        other => other,
    }
}

fn path(value: &OwnedValue) -> Option<String> {
    match unwrap(value) {
        Value::ObjectPath(path) => Some(path.as_str().to_owned()),
        _ => None,
    }
}

fn paths(value: &OwnedValue) -> Vec<String> {
    let Value::Array(array) = unwrap(value) else {
        return Vec::new();
    };
    array
        .iter()
        .filter_map(|item| match item {
            Value::ObjectPath(path) => Some(path.as_str().to_owned()),
            _ => None,
        })
        .collect()
}

fn path_array(items: &[String]) -> Result<Value<'static>, SecretError> {
    let mut array = Array::new(&Signature::ObjectPath);
    for item in items {
        array.append(Value::ObjectPath(ObjectPath::try_from(item.clone())?))?;
    }
    Ok(Value::Array(array))
}

fn attributes(name: &str, host: &str) -> Result<Value<'static>, SecretError> {
    let mut dict = Dict::new(&Signature::Str, &Signature::Str);
    dict.append(Value::from("application"), Value::from(APPLICATION))?;
    dict.append(Value::from("kiekje-uploader"), Value::from(name.to_owned()))?;
    dict.append(Value::from("kiekje-host"), Value::from(host.to_owned()))?;
    Ok(Value::Dict(dict))
}

fn secret_bytes(value: &OwnedValue) -> Option<Vec<u8>> {
    let Value::Dict(secrets) = unwrap(value) else {
        return None;
    };
    let (_, secret) = secrets.iter().next()?;
    let Value::Structure(secret) = secret else {
        return None;
    };
    let Value::Array(bytes) = secret.fields().get(2)? else {
        return None;
    };
    bytes
        .iter()
        .map(|byte| match byte {
            Value::U8(byte) => Some(*byte),
            _ => None,
        })
        .collect()
}

/// Reads the upload token stored for the uploader called `name` that sends to `host`.
///
/// Blocks on D-Bus and may wait for the user to unlock the keyring, so call it off the GTK
/// main thread.
///
/// # Examples
///
/// ```ignore
/// let token = secret::read("mine", "i.example.dev")?;
/// ```
pub fn read(name: &str, host: &str) -> Result<String, SecretError> {
    let keyring = Keyring::open()?;
    let items = keyring.search(name, host)?;
    if items.is_empty() {
        return Err(SecretError::Missing);
    }
    let session = ObjectPath::try_from(keyring.session.clone())?;
    let reply = keyring.service(
        "GetSecrets",
        vec![path_array(&items)?, Value::ObjectPath(session)],
    )?;
    let bytes = reply
        .first()
        .and_then(secret_bytes)
        .ok_or(SecretError::Missing)?;
    String::from_utf8(bytes).map_err(|_| SecretError::NotText)
}

/// Returns whether a token is stored for the uploader called `name` that sends to `host`,
/// without unlocking the keyring.
///
/// # Examples
///
/// ```ignore
/// if !secret::exists("mine", "i.example.dev")? { println!("no token"); }
/// ```
pub fn exists(name: &str, host: &str) -> Result<bool, SecretError> {
    let connection = Connection::session().map_err(SecretError::Unavailable)?;
    let reply = call(
        &connection,
        SERVICE_PATH,
        SERVICE_INTERFACE,
        "SearchItems",
        vec![attributes(name, host)?],
    )
    .map_err(SecretError::Unavailable)?;
    Ok(reply.iter().any(|items| !paths(items).is_empty()))
}

/// Stores `token` as the upload token for the uploader called `name` that sends to `host`,
/// replacing an older one.
///
/// Blocks on D-Bus and may wait for the user to unlock the keyring, so call it off the GTK
/// main thread.
///
/// # Examples
///
/// ```ignore
/// secret::store("mine", "i.example.dev", "Bearer abc")?;
/// ```
pub fn store(name: &str, host: &str, token: &str) -> Result<(), SecretError> {
    let keyring = Keyring::open()?;
    let collection = keyring
        .service("ReadAlias", vec![Value::from("default")])?
        .first()
        .and_then(path)
        .filter(|path| path != NO_PROMPT)
        .ok_or(SecretError::NoCollection)?;
    let locked = call(
        &keyring.connection,
        &collection,
        "org.freedesktop.DBus.Properties",
        "Get",
        vec![
            Value::from("org.freedesktop.Secret.Collection"),
            Value::from("Locked"),
        ],
    )?;
    if locked
        .first()
        .is_some_and(|value| matches!(unwrap(value), Value::Bool(true)))
    {
        keyring.unlock(std::slice::from_ref(&collection))?;
    }
    let mut properties = Dict::new(&Signature::Str, &Signature::Variant);
    properties.append(
        Value::from("org.freedesktop.Secret.Item.Label"),
        Value::new(Value::from(format!("Kiekje upload token for {name}"))),
    )?;
    properties.append(
        Value::from("org.freedesktop.Secret.Item.Attributes"),
        Value::new(attributes(name, host)?),
    )?;
    let secret = StructureBuilder::new()
        .append_field(Value::ObjectPath(ObjectPath::try_from(
            keyring.session.clone(),
        )?))
        .append_field(Value::from(Vec::<u8>::new()))
        .append_field(Value::from(token.as_bytes().to_vec()))
        .append_field(Value::from("text/plain"))
        .build()?;
    let reply = call(
        &keyring.connection,
        &collection,
        "org.freedesktop.Secret.Collection",
        "CreateItem",
        vec![
            Value::Dict(properties),
            Value::Structure(secret),
            Value::Bool(true),
        ],
    )?;
    let prompt = reply.get(1).and_then(path).ok_or(SecretError::Reply)?;
    if prompt != NO_PROMPT {
        keyring.prompt(&prompt)?;
    }
    Ok(())
}
