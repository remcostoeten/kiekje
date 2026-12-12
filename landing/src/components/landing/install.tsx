import { useRef, useState, type KeyboardEvent } from "react";

import { INSTALL_METHODS, LINKS, type Release } from "@/kiekje/content";
import { fillTemplate, type Arch } from "@/kiekje/release";
import { tokenizeShell } from "@/shared/helpers/shell";
import { track } from "@/shared/helpers/track";

import { CopyButton } from "./copy-button";
import { Downloads } from "./downloads";
import { Icon } from "./icons";
import { InstallMark } from "./install-mark";
import { Mascot } from "./mascot";
import { useCommandMorph, useInView, useSlidingMark } from "./use-install-motion";

type Props = {
  release: Release;
};

function nextTab(key: string, index: number, last: number) {
  switch (key) {
    case "ArrowRight":
    case "ArrowDown":
      return index === last ? 0 : index + 1;
    case "ArrowLeft":
    case "ArrowUp":
      return index === 0 ? last : index - 1;
    case "Home":
      return 0;
    case "End":
      return last;
    default:
      return -1;
  }
}

function breakAfterSlashes(text: string) {
  return text
    .split(/(?<=\/)/)
    .flatMap((part, index) => (index === 0 ? [part] : [<wbr key={index} />, part]));
}

export function Install({ release }: Props) {
  const [active, setActive] = useState(INSTALL_METHODS[0]?.id ?? "");
  const section = useRef<HTMLElement>(null);
  const live = useInView(section);
  const [arch, setArch] = useState<Arch>("x86");
  const { box, action, rest, capture } = useCommandMorph(`${active} ${arch}`);
  const { list, pill } = useSlidingMark(active);
  const tabs = useRef<Array<HTMLButtonElement | null>>([]);
  const method = INSTALL_METHODS.find((item) => item.id === active) ?? INSTALL_METHODS[0];
  const commands = method ? fillTemplate(method.commands, release.version, arch) : "";

  function select(id: string) {
    if (id === active) return;
    capture();
    setActive(id);
  }

  function switchArch(next: Arch) {
    capture();
    setArch(next);
  }

  function onKeyDown(event: KeyboardEvent<HTMLButtonElement>) {
    const index = INSTALL_METHODS.findIndex((item) => item.id === active);
    const next = nextTab(event.key, index, INSTALL_METHODS.length - 1);
    const target = INSTALL_METHODS[next];
    if (!target) return;
    event.preventDefault();
    select(target.id);
    tabs.current[next]?.focus();
  }

  return (
    <section
      ref={section}
      id="install"
      className="kk-section kk-get"
      data-live={live}
      aria-labelledby="install-title"
    >
      <div className="kk-container kk-get-inner">
        <span className="kk-get-icon">
          <Mascot />
        </span>
        <h2 id="install-title" className="kk-get-title">
          Take your first kiekje.
        </h2>
        <p className="kk-get-sub">
          Version {release.version} is still early, so expect a few bugs.
        </p>

        <div ref={list} className="kk-get-marks" role="tablist" aria-label="Install method">
          <span ref={pill} className="kk-get-pill" role="presentation" />
          {INSTALL_METHODS.map((item, index) => (
            <button
              key={item.id}
              ref={(node) => {
                tabs.current[index] = node;
              }}
              type="button"
              role="tab"
              id={`install-tab-${item.id}`}
              aria-selected={item.id === active}
              aria-controls="install-panel"
              aria-label={item.label}
              title={item.label}
              tabIndex={item.id === active ? 0 : -1}
              className="kk-get-mark"
              onClick={() => select(item.id)}
              onKeyDown={onKeyDown}
            >
              <InstallMark mark={item.mark} />
            </button>
          ))}
        </div>
        <p className="kk-get-name" aria-hidden="true">
          <span key={active}>{method?.label}</span>
        </p>

        {method && (
          <div
            className="kk-get-panel"
            role="tabpanel"
            id="install-panel"
            aria-labelledby={`install-tab-${method.id}`}
          >
            <div className="kk-get-chip">
              <span ref={box} className="kk-get-box" aria-hidden="true" />
              <pre key={method.id}>
                <code>
                  {tokenizeShell(commands).map((token, index) =>
                    token.kind === "space" ? (
                      token.text
                    ) : (
                      <span key={index} data-shell={token.kind}>
                        {breakAfterSlashes(token.text)}
                      </span>
                    ),
                  )}
                </code>
              </pre>
              <div ref={action} className="kk-get-action">
                <CopyButton key={method.id} text={commands} method={method.id} />
              </div>
            </div>
            <p key={method.id} className="kk-get-note">
              {method.note}
            </p>
          </div>
        )}

        <div ref={rest} className="kk-get-rest">
          <Downloads release={release} arch={arch} onArch={switchArch} />
          <p className="kk-get-lead">
            Open Kiekje from your app menu and drag over the part you want. After that, press Print.
            <br />
            Hyprland, GNOME and Sway need{" "}
            <a className="kk-inline-link" href={LINKS.start}>
              one more step
            </a>
            .
          </p>

          <nav className="kk-get-links" aria-label="Release links">
            <a href={release.url} onClick={() => track("release_open", { from: "install" })}>
              All downloads
              <Icon name="external" size={15} />
            </a>
            <a href={LINKS.install}>
              Install guide
              <Icon name="external" size={15} />
            </a>
            <a href={LINKS.notes}>
              Release notes
              <Icon name="external" size={15} />
            </a>
          </nav>
        </div>
      </div>
    </section>
  );
}
