/// <reference types="svelte" />
/// <reference types="vite/client" />

interface ImportMetaEnv {
  /** Base URL of the API, e.g. https://<domain>. Empty: same origin (dev proxy). */
  readonly VITE_API_URL?: string;
}

interface ImportMeta {
  readonly env: ImportMetaEnv;
}

/** The app's version, from package.json (see vite.config.ts). */
declare const __RAHVO_VERSION__: string;
