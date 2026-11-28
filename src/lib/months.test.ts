import { describe, expect, it } from "vitest";
import { currentMonth, monthShort, monthTitle, nextMonth, yearMarker } from "./months";

describe("mois", () => {
  it("formate en français", () => {
    expect(monthTitle("2026-11")).toBe("Novembre 2026");
    expect(monthShort("2026-02")).toBe("févr.");
  });

  it("passe au mois suivant, y compris en fin d'année", () => {
    expect(nextMonth("2026-11")).toBe("2026-12");
    expect(nextMonth("2026-12")).toBe("2027-01");
  });

  it("marque l'année sur janvier seulement", () => {
    expect(yearMarker("2027-01")).toBe("2027");
    expect(yearMarker("2027-02")).toBeNull();
  });

  it("donne le mois en cours", () => {
    expect(currentMonth(new Date(2026, 10, 28))).toBe("2026-11");
  });
});
