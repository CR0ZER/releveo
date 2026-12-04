import { keepPreviousData, useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useEffect, useRef } from "react";
import {
  type AccountSummary_Serialize as AccountSummary,
  type CsvMapping_Serialize as CsvMapping,
  commands,
  type ImportReport_Serialize as ImportReport,
  type InsertedSchedules,
  type MonthDetail_Serialize as MonthDetail,
  type MonthSummary,
  type RuleInput_Deserialize as RuleInput,
  type StatementCheck_Serialize as StatementCheck,
  type StatementInput,
  type StatementPlanInput,
  type TransactionInput_Deserialize as TransactionInput,
  type TransactionRow_Serialize as TransactionRow,
  type WalletStats_Serialize as WalletStats,
} from "@/lib/bindings";

export type {
  AccountSummary,
  ImportReport,
  MonthDetail,
  MonthSummary,
  StatementCheck,
  StatementInput,
  TransactionInput,
  TransactionRow,
  WalletStats,
};

/** Toutes les données du portefeuille partagent ce préfixe : un import ou une
 * réinitialisation les invalide d'un coup. */
const WALLET = ["wallet"] as const;

export function useWalletStats() {
  return useQuery({ queryKey: [...WALLET, "stats"], queryFn: () => commands.walletStats() });
}

export function useAccounts() {
  return useQuery({ queryKey: [...WALLET, "accounts"], queryFn: () => commands.accounts() });
}

export function useMonths(accountId: number | null) {
  return useQuery({
    queryKey: [...WALLET, "months", accountId],
    queryFn: () => commands.months(accountId),
  });
}

export function useMonthDetail(month: string | null, accountId: number | null) {
  return useQuery({
    queryKey: [...WALLET, "month", month, accountId],
    queryFn: () => commands.monthDetail(month ?? "", accountId),
    enabled: month !== null,
    placeholderData: (previous) => previous,
  });
}

/** Les années qui contiennent des opérations (`month` vaut `AAAA`). */
export function useYears(accountId: number | null, enabled: boolean) {
  return useQuery({
    queryKey: [...WALLET, "years", accountId],
    queryFn: () => commands.years(accountId),
    enabled,
  });
}

export function useYearDetail(year: number | null, accountId: number | null) {
  return useQuery({
    queryKey: [...WALLET, "year", year, accountId],
    queryFn: () => commands.yearDetail(year ?? 0, accountId),
    enabled: year !== null,
    placeholderData: (previous) => previous,
  });
}

export function useImportHomebank() {
  const client = useQueryClient();
  return useMutation({
    mutationFn: (path: string) => commands.importHomebank(path),
    onSuccess: () => client.invalidateQueries({ queryKey: WALLET }),
  });
}

export function useCategories() {
  return useQuery({ queryKey: [...WALLET, "categories"], queryFn: () => commands.categories() });
}

export function useSetStatus() {
  const client = useQueryClient();
  return useMutation({
    mutationFn: ({ ids, status }: { ids: number[]; status: string }) =>
      commands.setStatus(ids, status),
    onSuccess: () => client.invalidateQueries({ queryKey: WALLET }),
  });
}

export function useSetCategory() {
  const client = useQueryClient();
  return useMutation({
    mutationFn: ({ id, categoryId }: { id: number; categoryId: number | null }) =>
      commands.setCategory(id, categoryId),
    onSuccess: () => client.invalidateQueries({ queryKey: WALLET }),
  });
}

export function usePayees() {
  return useQuery({ queryKey: [...WALLET, "payees"], queryFn: () => commands.payees() });
}

export function useCreateTransaction() {
  const client = useQueryClient();
  return useMutation({
    mutationFn: (input: TransactionInput) => commands.createTransaction(input),
    onSuccess: () => client.invalidateQueries({ queryKey: WALLET }),
  });
}

export function useUpdateTransaction() {
  const client = useQueryClient();
  return useMutation({
    mutationFn: ({ id, input }: { id: number; input: TransactionInput }) =>
      commands.updateTransaction(id, input),
    onSuccess: () => client.invalidateQueries({ queryKey: WALLET }),
  });
}

export function useDeleteTransactions() {
  const client = useQueryClient();
  return useMutation({
    mutationFn: (ids: number[]) => commands.deleteTransactions(ids),
    onSuccess: () => client.invalidateQueries({ queryKey: WALLET }),
  });
}

export function useReconcileTransactions() {
  const client = useQueryClient();
  return useMutation({
    mutationFn: (ids: number[]) => commands.reconcileTransactions(ids),
    onSuccess: () => client.invalidateQueries({ queryKey: WALLET }),
  });
}

/** Les soldes d'un relevé face à ceux de Releveo (`null` : relevé incomplet). */
export function useStatementCheck(input: StatementInput | null) {
  return useQuery({
    queryKey: [...WALLET, "statement-check", input],
    queryFn: () => commands.statementCheck(input as StatementInput),
    enabled: input !== null,
    placeholderData: (previous) => previous,
    retry: false,
  });
}

/** Où reprendre le prochain relevé d'un compte. */
export function useStatementStart(accountId: number) {
  return useQuery({
    queryKey: [...WALLET, "statement-start", accountId],
    queryFn: () => commands.statementStart(accountId),
  });
}

export function useReconcileStatement() {
  const client = useQueryClient();
  return useMutation({
    mutationFn: (input: StatementInput) => commands.reconcileStatement(input),
    onSuccess: () => client.invalidateQueries({ queryKey: WALLET }),
  });
}

export function useResetWallet() {
  const client = useQueryClient();
  return useMutation({
    mutationFn: () => commands.resetWallet(),
    onSuccess: () => client.invalidateQueries({ queryKey: WALLET }),
  });
}

// --- Référentiels : catégories, tiers, tags --------------------------------

export function useCategoriesAdmin() {
  return useQuery({
    queryKey: [...WALLET, "categories-admin"],
    queryFn: () => commands.categoriesAdmin(),
  });
}

export function useTagsAdmin() {
  return useQuery({ queryKey: [...WALLET, "tags-admin"], queryFn: () => commands.tagsAdmin() });
}

/** Mutation qui rafraîchit tout le portefeuille une fois faite. */
export function useWalletMutation<T, R>(fn: (args: T) => Promise<R>) {
  const client = useQueryClient();
  return useMutation({
    mutationFn: fn,
    onSuccess: () => client.invalidateQueries({ queryKey: WALLET }),
  });
}

export function useAccountsAdmin() {
  return useQuery({
    queryKey: [...WALLET, "accounts-admin"],
    queryFn: () => commands.accountsAdmin(),
  });
}

export function useBackups() {
  return useQuery({ queryKey: [...WALLET, "backups"], queryFn: () => commands.backups() });
}

/** Restaurer remplace tout : on relit toutes les données. */
export function useRestoreBackup() {
  const client = useQueryClient();
  return useMutation({
    mutationFn: (fileName: string) => commands.restoreBackup(fileName),
    onSuccess: () => client.invalidateQueries(),
  });
}

/**
 * Aperçu de l'import d'un relevé bancaire ; `accounts[i]` force le compte du
 * relevé `i`, `csv` la correspondance des colonnes d'un CSV.
 */
export function useBankImportPreview(
  path: string,
  accounts: (number | null)[],
  csv: CsvMapping | null,
) {
  return useQuery({
    queryKey: ["bank-import", path, accounts, csv],
    queryFn: () => commands.bankImportPreview(path, accounts, csv),
    // L'aperçu dépend de la base : toujours le recalculer à l'ouverture.
    gcTime: 0,
    // Pendant qu'une nouvelle correspondance est lue, l'aperçu précédent reste affiché.
    placeholderData: keepPreviousData,
  });
}

export function useImportBankFile() {
  const client = useQueryClient();
  return useMutation({
    mutationFn: (args: { path: string; plans: StatementPlanInput[]; csv: CsvMapping | null }) =>
      commands.importBankFile(args.path, args.plans, args.csv),
    onSuccess: () => client.invalidateQueries({ queryKey: WALLET }),
  });
}

// --- Règles d'affectation ------------------------------------------------------

export function useRules() {
  return useQuery({ queryKey: [...WALLET, "rules"], queryFn: () => commands.rules() });
}

/** Opérations concernées par une règle en cours de saisie (`null` : rien à chercher). */
export function useRulePreview(input: RuleInput | null) {
  return useQuery({
    queryKey: [...WALLET, "rule-preview", input],
    queryFn: () => commands.rulePreview(input as RuleInput),
    enabled: input !== null,
    placeholderData: keepPreviousData,
    retry: false,
  });
}

// --- Échéances -------------------------------------------------------------------

export function useSchedules() {
  return useQuery({ queryKey: [...WALLET, "schedules"], queryFn: () => commands.schedules() });
}

let dueInserted: Promise<InsertedSchedules> | null = null;

/**
 * Insère les échéances arrivées, une fois par lancement de l'app, et
 * rafraîchit le portefeuille. Renvoie ce qui a été ajouté.
 */
export function useInsertDueSchedules(onInserted: (inserted: InsertedSchedules) => void) {
  const client = useQueryClient();
  const callback = useRef(onInserted);
  useEffect(() => {
    callback.current = onInserted;
  });
  useEffect(() => {
    if (dueInserted) return;
    dueInserted = commands.insertDueSchedules();
    dueInserted
      .then((inserted) => {
        if (inserted.count === 0) return;
        void client.invalidateQueries({ queryKey: WALLET });
        callback.current(inserted);
      })
      .catch(() => {
        // Réessayé au prochain lancement.
      });
  }, [client]);
}
