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
