import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import {
  type AccountSummary_Serialize as AccountSummary,
  commands,
  type ImportReport_Serialize as ImportReport,
  type MonthDetail_Serialize as MonthDetail,
  type MonthSummary,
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

/** Aperçu de l'import d'un relevé bancaire ; `accounts[i]` force le compte du relevé `i`. */
export function useBankImportPreview(path: string, accounts: (number | null)[]) {
  return useQuery({
    queryKey: ["bank-import", path, accounts],
    queryFn: () => commands.bankImportPreview(path, accounts),
    // L'aperçu dépend de la base : toujours le recalculer à l'ouverture.
    gcTime: 0,
  });
}

export function useImportBankFile() {
  const client = useQueryClient();
  return useMutation({
    mutationFn: (args: { path: string; plans: StatementPlanInput[] }) =>
      commands.importBankFile(args.path, args.plans),
    onSuccess: () => client.invalidateQueries({ queryKey: WALLET }),
  });
}
