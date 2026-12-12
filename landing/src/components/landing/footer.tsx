import { FOOTER, LINKS } from "@/kiekje/content";

export function Footer() {
  return (
    <footer className="kk-footer">
      <div className="kk-container kk-footer-inner">
        <div className="kk-footer-brand">
          <p className="kk-footer-name">Kiekje</p>
          <p className="kk-footer-meta">
            By{" "}
            <a href="https://remcostoeten.nl" target="blank">
              Remco Stoeten
            </a>
            . <a href={LINKS.license}>MIT license</a>.{" "}
          </p>
        </div>
        <nav className="kk-footer-cols" aria-label="Footer">
          {FOOTER.map((column) => (
            <div key={column.title}>
              <h2 className="kk-footer-title">{column.title}</h2>
              <ul>
                {column.links.map((link) => (
                  <li key={link.label}>
                    <a href={link.href}>{link.label}</a>
                  </li>
                ))}
              </ul>
            </div>
          ))}
        </nav>
      </div>
    </footer>
  );
}
