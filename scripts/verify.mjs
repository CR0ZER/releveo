#!/usr/bin/env node
// Vérification complète du projet, lancée automatiquement avant chaque `git push`
// (voir .githooks/pre-push). Remplace la CI GitHub, qui n'est pas disponible.
//
//   npm run verify            tout vérifier
//   git push --no-verify      pousser sans vérifier (à éviter)

import { spawnSync } from "node:child_process";

const steps = [
  { name: "Interface : types", cmd: "npm run --silent typecheck" },
  { name: "Interface : lint", cmd: "npm run --silent lint" },
  { name: "Interface : format", cmd: "npm run --silent format:check" },
  { name: "Interface : tests", cmd: "npm run --silent test" },
  { name: "Rust : format", cmd: "cargo fmt --all --check" },
  { name: "Rust : clippy", cmd: "cargo clippy --workspace --all-targets --quiet -- -D warnings" },
  // Les tests Rust régénèrent aussi src/lib/bindings.ts.
  { name: "Rust : tests", cmd: "cargo test --workspace --quiet" },
  {
    name: "Bindings TypeScript à jour",
    cmd: "git diff --exit-code -- src/lib/bindings.ts",
    hint: "src/lib/bindings.ts a changé : commite le fichier régénéré puis pousse à nouveau.",
  },
];

const start = Date.now();
for (const [i, step] of steps.entries()) {
  const label = `[${i + 1}/${steps.length}] ${step.name}`;
  process.stdout.write(`${label}…\n`);
  const t0 = Date.now();
  const result = spawnSync(step.cmd, { shell: true, stdio: ["ignore", "pipe", "pipe"] });
  const seconds = ((Date.now() - t0) / 1000).toFixed(1);

  if (result.status !== 0) {
    process.stdout.write(result.stdout);
    process.stderr.write(result.stderr);
    process.stderr.write(`\n✗ Échec : ${step.name} (${seconds} s)\n`);
    if (step.hint) process.stderr.write(`  ${step.hint}\n`);
    process.stderr.write(
      "  Corrige le problème, ou pousse sans vérifier avec `git push --no-verify`.\n",
    );
    process.exit(1);
  }
  process.stdout.write(`    ok (${seconds} s)\n`);
}

const total = ((Date.now() - start) / 1000).toFixed(0);
process.stdout.write(`\n✓ Tout est bon (${total} s).\n`);
