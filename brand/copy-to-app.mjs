// The brand folder is the original; the app window ships with copies.
import { copyFileSync, mkdirSync } from 'node:fs';
mkdirSync('app/ui/brand', { recursive: true });
for (const file of ['tokens.css', 'logo/logo.svg', 'logo/logo-light.svg']) {
  copyFileSync(`brand/${file}`, `app/ui/brand/${file.split('/').pop()}`);
}
