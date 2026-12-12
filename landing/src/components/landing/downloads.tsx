import { DOWNLOADS, type Release } from "@/kiekje/content";
import { findDownload, type Arch, type DownloadLink } from "@/kiekje/release";
import { track } from "@/shared/helpers/track";

import { InstallMark } from "./install-mark";

type Props = {
  release: Release;
  arch: Arch;
  onArch: (arch: Arch) => void;
};

function describe(type: string, link: DownloadLink, newest: string) {
  if (link.version !== newest) return `${type}, ${link.version.replace(/^[\d.]+-/, "")}`;
  return link.size ? `${type}, ${(link.size / 1e6).toFixed(1)} MB` : type;
}

export function Downloads({ release, arch, onArch }: Props) {
  const other = arch === "x86" ? "arm" : "x86";

  return (
    <>
      <p className="kk-get-or" id="install-downloads">
        Or download the file for your system
      </p>
      <ul key={arch} className="kk-get-downloads" aria-labelledby="install-downloads">
        {DOWNLOADS.map((download) => {
          const link = findDownload(release, download, arch);
          if (!link) return null;
          return (
            <li key={download.id}>
              <a
                className="kk-get-download"
                href={link.href}
                onClick={() => track("release_open", { from: "download", file: download.id })}
              >
                <InstallMark mark={download.mark} />
                <span>
                  <strong>{download.label}</strong>
                  {describe(download.type, link, release.version)}
                </span>
              </a>
            </li>
          );
        })}
      </ul>
      <button type="button" className="kk-get-arch" onClick={() => onArch(other)}>
        {arch === "x86" ? "Show files for ARM computers" : "Show files for Intel and AMD computers"}
      </button>
    </>
  );
}
