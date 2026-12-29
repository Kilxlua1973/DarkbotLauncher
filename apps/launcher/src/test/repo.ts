// Dateien aus dem Repo in Tests lesen. Vitest läuft in apps/launcher (siehe package.json).
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';

export const REPO_ROOT = resolve(process.cwd(), '../..');
export const readRepoFile = (p: string) => readFileSync(resolve(REPO_ROOT, p), 'utf8');
