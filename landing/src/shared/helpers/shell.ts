export type ShellKind = "command" | "sudo" | "sub" | "flag" | "target" | "operator" | "space";

export type ShellToken = { kind: ShellKind; text: string };

const OPERATORS = new Set(["|", "&&", ";"]);
const SUBCOMMAND = /^[a-z][a-z-]*$/;

/**
 * @name tokenizeShell
 * @description Splits install commands into coloured parts: the program, sudo, its
 * subcommands, flags, targets such as URLs and packages, and operators. Joining the
 * token texts gives the input back unchanged.
 *
 * @example
 * tokenizeShell("sudo apt install ./kiekje.deb").map((token) => token.kind);
 */
export function tokenizeShell(source: string): ShellToken[] {
  let previous: ShellKind = "operator";
  let program = "";

  function kindOf(text: string): ShellKind {
    if (OPERATORS.has(text)) return "operator";
    if (previous === "operator" || previous === "sudo") {
      if (text === "sudo") return "sudo";
      program = text;
      return "command";
    }
    if (text.startsWith("-")) return "flag";
    const follows = previous === "command" || previous === "sub";
    return follows && program !== "cd" && SUBCOMMAND.test(text) ? "sub" : "target";
  }

  return source
    .split(/(\s+)/)
    .filter(Boolean)
    .map((text) => {
      if (/^\s/.test(text)) {
        if (text.includes("\n")) previous = "operator";
        return { kind: "space", text };
      }
      const kind = kindOf(text);
      previous = kind;
      return { kind, text };
    });
}
