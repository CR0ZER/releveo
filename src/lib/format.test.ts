import { describe, expect, it } from "vitest";
import { formatMoney } from "./format";

// Intl utilise des espaces insécables : on les normalise pour lire les tests.
// (`\s` couvre aussi les espaces insécables.)
const plain = (s: string) => s.replace(/\s/g, " ");

describe("formatMoney", () => {
  it("formate en euros, à la française", () => {
    expect(plain(formatMoney(-123456))).toBe("-1 234,56 €");
    expect(plain(formatMoney(5))).toBe("0,05 €");
    expect(plain(formatMoney(0))).toBe("0,00 €");
  });

  it("affiche le + quand on le demande", () => {
    expect(plain(formatMoney(1200, { signed: true }))).toBe("+12,00 €");
    expect(plain(formatMoney(0, { signed: true }))).toBe("0,00 €");
  });

  it("gère les autres devises", () => {
    expect(plain(formatMoney(1050, { currency: "USD" }))).toBe("10,50 $US");
  });

  it("refuse les montants non entiers", () => {
    expect(() => formatMoney(12.5)).toThrow(RangeError);
  });
});
