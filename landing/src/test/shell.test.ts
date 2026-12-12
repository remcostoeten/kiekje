import { describe, expect, it } from "vitest";

import { INSTALL_METHODS } from "@/kiekje/content";
import { tokenizeShell } from "@/shared/helpers/shell";

function kinds(source: string) {
  return tokenizeShell(source)
    .filter((token) => token.kind !== "space")
    .map((token) => token.kind);
}

describe("tokenizeShell", () => {
  it("keeps every install command intact", () => {
    for (const { commands } of INSTALL_METHODS) {
      expect(
        tokenizeShell(commands)
          .map((token) => token.text)
          .join(""),
      ).toBe(commands);
    }
  });

  it("tells sudo, program, subcommand and target apart", () => {
    expect(kinds("sudo apt install ./kiekje.deb")).toEqual(["sudo", "command", "sub", "target"]);
  });

  it("starts a new command after a pipe and on a new line", () => {
    expect(kinds("curl -fsSL https://kiekje.dev/get.sh | bash\ncd kiekje")).toEqual([
      "command",
      "flag",
      "target",
      "operator",
      "command",
      "command",
      "target",
    ]);
  });
});
