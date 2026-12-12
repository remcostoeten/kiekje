export const REPO = "https://github.com/remcostoeten/kiekje";
export const DOCS = "/docs";

export const LINKS = {
  repo: REPO,
  releases: `${REPO}/releases`,
  issues: `${REPO}/issues`,
  license: `${REPO}/blob/master/LICENSE`,
  docs: `${DOCS}/`,
  install: `${DOCS}/guide/install`,
  desktops: `${DOCS}/guide/desktops`,
  annotate: `${DOCS}/guide/annotate`,
  capture: `${DOCS}/guide/capture`,
  privacy: `${DOCS}/guide/privacy`,
  keys: `${DOCS}/reference/keys`,
  start: `${DOCS}/guide/getting-started`,
  features: `${DOCS}/reference/support#features`,
  cli: `${DOCS}/reference/cli`,
  notes: `${DOCS}/releases/`,
};

export type ReleaseFile = {
  name: string;
  size: number;
  version: string;
};

export type Release = {
  version: string;
  url: string;
  files?: ReleaseFile[];
};

export const FALLBACK_RELEASE: Release = {
  version: KIEKJE_APP_VERSION,
  url: `${REPO}/releases/tag/v${KIEKJE_APP_VERSION}`,
};

export type FooterColumn = {
  title: string;
  links: { label: string; href: string }[];
};

export const FOOTER: FooterColumn[] = [
  {
    title: "This page",
    links: [
      { label: "How it works", href: "#how" },
      { label: "Features", href: "#features" },
      { label: "Keys", href: "#keyboard" },
      { label: "Desktops", href: "#desktops" },
      { label: "Privacy", href: "#privacy" },
      { label: "Install", href: "#install" },
    ],
  },
  {
    title: "Guides",
    links: [
      { label: "Getting started", href: LINKS.start },
      { label: "Capture", href: LINKS.capture },
      { label: "Annotate", href: LINKS.annotate },
      { label: "Gallery", href: `${DOCS}/guide/gallery` },
      { label: "Record and share", href: `${DOCS}/guide/record-and-share` },
      { label: "Troubleshooting", href: `${DOCS}/guide/troubleshooting` },
    ],
  },
  {
    title: "Reference",
    links: [
      { label: "Command line", href: LINKS.cli },
      { label: "Keys", href: LINKS.keys },
      { label: "Configuration", href: `${DOCS}/reference/configuration` },
      { label: "Support matrix", href: `${DOCS}/reference/support` },
    ],
  },
  {
    title: "Project",
    links: [
      { label: "Releases", href: LINKS.releases },
      { label: "Release notes", href: LINKS.notes },
      { label: "Report an issue", href: LINKS.issues },
      { label: "Source on GitHub", href: LINKS.repo },
      { label: "MIT license", href: LINKS.license },
    ],
  },
];

export type PrivacyArt = "telemetry" | "update" | "upload" | "text";

export type Privacy = {
  title: string;
  body: string;
  art: PrivacyArt;
};

export const PRIVACY: Privacy[] = [
  {
    title: "No telemetry",
    art: "telemetry",
    body: "Kiekje doesn't track you or report crashes. Until you turn on one of the two settings here, it never goes online.",
  },
  {
    title: "Update check is off",
    art: "update",
    body: "Turn it on and Kiekje asks GitHub for new releases, at most once a day. It sends its own version number and nothing about you.",
  },
  {
    title: "Upload is off",
    art: "upload",
    body: "Turn it on to share a capture as a link, through Litterbox or your own host. Only the file you pick is sent, without its name.",
  },
  {
    title: "Text stays local",
    art: "text",
    body: "Kiekje reads text from your screen with Tesseract, on your own computer. The image and the text aren't sent anywhere.",
  },
];

export type InstallMark = "arch" | "terminal" | "debian" | "fedora" | "box" | "nix" | "code";

export type InstallMethod = {
  id: string;
  label: string;
  mark: InstallMark;
  commands: string;
  note: string;
};

export const INSTALL_METHODS: InstallMethod[] = [
  {
    id: "arch",
    label: "Arch",
    mark: "arch",
    commands: "yay -S kiekje-bin",
    note: "Installs the prebuilt version from the AUR. To compile it yourself, use yay -S kiekje.",
  },
  {
    id: "script",
    label: "Any distro",
    mark: "terminal",
    commands:
      "curl -fsSL https://raw.githubusercontent.com/remcostoeten/kiekje/master/get.sh | bash",
    note: "Finds the right package for your distro, verifies its checksum and installs it with sudo.",
  },
  {
    id: "debian",
    label: "Debian, Ubuntu",
    mark: "debian",
    commands: "sudo apt install ./kiekje_{PACKAGE}-1_{DEB}.deb",
    note: "Download the .deb below first, then run this in the same folder.",
  },
  {
    id: "fedora",
    label: "Fedora",
    mark: "fedora",
    commands: "sudo dnf install ./kiekje-{PACKAGE}-1.{ARCH}.rpm",
    note: "Download the .rpm below first, then run this in the same folder. On openSUSE, use sudo zypper install --allow-unsigned-rpm instead.",
  },
  {
    id: "flatpak",
    label: "Flatpak",
    mark: "box",
    commands: "flatpak install --user ./kiekje.flatpak",
    note: "Download the Flatpak below first, then run this in the same folder. On Plasma and Hyprland, the other packages capture faster.",
  },
  {
    id: "nix",
    label: "Nix",
    mark: "nix",
    commands: "nix profile install github:remcostoeten/kiekje",
    note: "Turn on the nix-command and flakes experimental features first.",
  },
  {
    id: "source",
    label: "Source",
    mark: "code",
    commands:
      "git clone https://github.com/remcostoeten/kiekje.git\ncd kiekje\ncargo install --path . --locked\nkiekje install-desktop-file",
    note: "You need Rust 1.85 or newer, GTK 4.14 and gtk4-layer-shell 1.1.",
  },
];

export type Download = {
  id: string;
  label: string;
  type: string;
  mark: InstallMark;
  file: string;
  arm: boolean;
};

export const DOWNLOADS: Download[] = [
  {
    id: "deb",
    label: "Debian, Ubuntu",
    type: ".deb",
    mark: "debian",
    file: "kiekje_{PACKAGE}-1_{DEB}.deb",
    arm: true,
  },
  {
    id: "rpm",
    label: "Fedora, openSUSE",
    type: ".rpm",
    mark: "fedora",
    file: "kiekje-{PACKAGE}-1.{ARCH}.rpm",
    arm: true,
  },
  {
    id: "flatpak",
    label: "Flatpak",
    type: ".flatpak",
    mark: "box",
    file: "kiekje.flatpak",
    arm: false,
  },
  {
    id: "tarball",
    label: "Other distros",
    type: ".tar.gz",
    mark: "terminal",
    file: "kiekje-{VERSION}-{ARCH}-linux.tar.gz",
    arm: true,
  },
];
