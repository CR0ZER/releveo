import { useQuery } from "@tanstack/react-query";
import { commands } from "@/lib/bindings";

function useAppInfo() {
  return useQuery({
    queryKey: ["app-info"],
    queryFn: async () => {
      const result = await commands.appInfo();
      if (result.status === "error") throw new Error(result.error.message);
      return result.data;
    },
  });
}

function formatDate(iso: string) {
  return new Intl.DateTimeFormat("fr-FR", { dateStyle: "long", timeStyle: "short" }).format(
    new Date(iso),
  );
}

export function ReglagesPage() {
  const { data, error, isPending } = useAppInfo();

  return (
    <div className="mx-auto flex max-w-3xl flex-col gap-8 p-10">
      <h1 className="text-2xl font-semibold">Réglages</h1>

      <section aria-labelledby="a-propos" className="rounded-xl border bg-card p-6">
        <h2 id="a-propos" className="mb-4 text-lg font-semibold">
          À propos
        </h2>
        {isPending && <p className="text-sm text-muted-foreground">Chargement…</p>}
        {error && (
          <p role="alert" className="text-sm text-destructive">
            Impossible de lire les informations : {error.message}
          </p>
        )}
        {data && (
          <dl className="grid grid-cols-[max-content_1fr] gap-x-8 gap-y-3 text-sm">
            <dt className="text-muted-foreground">Version</dt>
            <dd className="tabular">{data.version}</dd>
            <dt className="text-muted-foreground">Base de données</dt>
            <dd className="font-mono text-xs break-all select-text">
              {data.dbPath ?? "en mémoire"}
            </dd>
            <dt className="text-muted-foreground">Version du schéma</dt>
            <dd className="tabular">{data.schemaVersion}</dd>
            <dt className="text-muted-foreground">Créée le</dt>
            <dd>{formatDate(data.dbCreatedAt)}</dd>
          </dl>
        )}
      </section>
    </div>
  );
}
