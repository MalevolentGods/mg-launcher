import type { Part } from "../views/PluginSelection";
import type { Request } from "./client";
export type Send = (request: Request) => Promise<unknown>;
export type ProductData = {
  approval?: { id: string; version: string; reason: string };
  selected?: string[];
  automatic?: boolean;
  pin?: string;
  update?: boolean;
  updateBytes?: number;
  backup?: string;
  repairable?: boolean;
  history?: { releaseId: number; version: string }[];
  parts?: Part[];
  id: string;
  name: string;
  category: "game" | "application" | "plugin";
  description: string;
  version: string | null;
  installed?: string;
  health?: string;
  notes: string;
  featuredRank?: number;
  favorite: boolean;
  revision: number;
  reason?: string;
};
export type Snapshot = {
  launcherVersion?: string;
  revision: number;
  status: string;
  operations?: Operation[];
  profile: string;
  products: ProductData[];
  folder?: string;
  retryAt?: number;
  lastSuccess?: number;
};
export type Quote = {
  elevation: boolean;
  backup?: string;
  action: import("./client").Action;
  version?: string;
  destinations?: string[];
  removed?: string[];
  healthy?: boolean;
  quoteId: string;
  bytes: number;
  peak: number;
  destination: string;
  components: string[];
};
export type Location = { rootId: string; path: string };
export type Browse = {
  downloads?: (history: boolean) => void;
  run: Send;
  offline: boolean;
  operations?: Operation[];
  products: ProductData[];
  open: (id: string) => void;
  favorite: (p: ProductData) => void;
};
export const category = {
  game: "Game",
  application: "Application",
  plugin: "Audio plugin",
};

export type Operation = {
  id: string;
  name: string;
  productId: string;
  action: string;
  phase: string;
  rolledBack?: boolean;
  restoredVersion?: string | null;
  position: number;
  speed?: number;
  attempt?: number;
  retryAt?: number;
  bytes: number;
  total: number;
  guidance?: string;
  actions: ("pause" | "resume" | "cancel" | "retry")[];
};

export type Build = {
  tag: string;
  beta: boolean;
  digest: string;
  size: number;
  disk: number;
};
export type Game = {
  connect?: boolean;
  os: string;
  id: string;
  title: string;
  genre: string;
  description: string;
  installed: string | null;
  versions: Build[];
  enabled: boolean;
  policy?: { auto: boolean; pin: boolean };
  note?: string;
};
export type Version = {
  digest: string;
  tag: string;
  beta: boolean;
  approved: boolean;
  minimum: string;
  hold?: string;
  compatible: boolean;
  size: number;
  disk: number;
  results: {
    host: string;
    hostVersion: string;
    scope: string;
    outcome: string;
    os: string;
  }[];
};
export type Plugin = {
  os: string;
  installed: string | null;
  id: string;
  title: string;
  genre: string;
  description: string;
  host: string;
  path: string;
  state: {
    active: string;
    beta: boolean;
    pin: boolean;
    auto: boolean;
    backup: string;
  };
  versions: Version[];
  offlineBackup?: Pick<Version, "tag" | "digest" | "compatible"> | null;
  adopt: string | null;
  conflict: string;
  note: string;
};

// The read model is deliberately separate from mutation requests. A product
// key is for selection and routing. A reference is never a quote or consent.
type CatalogDetails =
  | { source: "games"; id: `games:${string}`; details: Game }
  | { source: "plugins"; id: `plugins:${string}`; details: Plugin }
  | { source: "fixtures"; id: `fixtures:${string}`; details: ProductData };
export type CatalogProduct = CatalogDetails & {
  review?: string;
  favorite?: boolean;
  declined?: string | null;
  activeDigest?: string;
  localBackup?: { tag: string; digest: string };
  repairable?: boolean;
  name: string;
  category: ProductData["category"];
  installed: string | null;
  actions: (
    | "favorite"
    | "pin"
    | "automatic"
    | "prereleases"
    | "launch"
    | "components"
    | "verify"
    | "repair"
    | "uninstall"
  )[];
  reason: string | null;
  releases: {
    reference: string;
    version: string;
    action:
      "install" | "switch" | "rollback" | "update" | "restore" | "adopt" | null;
    reason: string | null;
  }[];
};
export type Account = {
  status:
    | "unconfigured"
    | "checking"
    | "signedIn"
    | "saved"
    | "signedOut"
    | "expired"
    | "unavailable";
  email?: string;
  expiresAt?: number;
  legacy?: boolean;
  warning?: string | null;
};
export type CatalogSnapshot = {
  account?: Account;
  batchOutcomes?: Record<string, string>;
  launcherVersion?: string;
  revision: number;
  feeds: {
    source: CatalogDetails["source"];
    sequence: string | null;
    status: string;
    warning: string | null;
    lastSuccess: number | null;
    retryAt: number | null;
  }[];
  products: CatalogProduct[];
  operations: (Operation & { productId: CatalogDetails["id"] })[];
  folder: string | null;
};
