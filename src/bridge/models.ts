import type { Part } from "../views/PluginSelection";
import type { Request } from "./client";
export type Send = (request: Request) => Promise<unknown>;
export type ProductData = {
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
  profile: string;
  products: ProductData[];
  folder?: string;
  lastSuccess?: number;
};
export type Quote = {
  quoteId: string;
  bytes: number;
  peak: number;
  destination: string;
  components: string[];
};
export type Location = { rootId: string; path: string };
export type Browse = {
  products: ProductData[];
  open: (id: string) => void;
  favorite: (p: ProductData) => void;
};
export const category = {
  game: "Game",
  application: "Application",
  plugin: "Audio plugin",
};
