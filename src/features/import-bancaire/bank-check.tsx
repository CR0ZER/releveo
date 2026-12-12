import { Check } from "lucide-react";
import { Amount } from "@/components/money/amount";
import type { BankCheck } from "@/lib/bindings";
import { formatShortDay } from "@/lib/format";

/**
 * Le solde de la banque (relevé importé) face au solde pointé à la même date :
 * quand tout le relevé est pointé, les deux sont égaux.
 */
export function BankCheckLine({ check, currency }: { check: BankCheck; currency: string }) {
  const gap = check.pointedBalance - check.bankBalance;
  if (gap === 0) {
    return (
      <p className="-mt-4 flex items-center gap-2 text-[13.5px] text-income">
        <Check className="size-4" strokeWidth={2.5} aria-hidden="true" />
        Ton solde pointé correspond au solde de la banque au {formatShortDay(check.date)} :{" "}
        <Amount cents={check.bankBalance} currency={currency} className="discret font-medium" />
      </p>
    );
  }
  return (
    <p className="-mt-4 flex flex-wrap items-baseline gap-x-5 gap-y-1 text-[13.5px] text-muted-foreground">
      <span>
        Solde de la banque au {formatShortDay(check.date)} :{" "}
        <Amount cents={check.bankBalance} currency={currency} className="discret text-foreground" />
      </span>
      <span>
        Ton solde pointé :{" "}
        <Amount
          cents={check.pointedBalance}
          currency={currency}
          className="discret text-foreground"
        />
      </span>
      <span>
        Écart :{" "}
        <Amount
          cents={gap}
          currency={currency}
          signed
          className="discret font-medium text-expense"
        />
      </span>
    </p>
  );
}
