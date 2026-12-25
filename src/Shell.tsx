import { useState, useLayoutEffect, useRef, type ReactNode } from "react";
import {
  Compass,
  CloudDownload,
  LibraryBig,
  Settings2,
  RefreshCw,
} from "lucide-react";
import mark from "./mark.svg";
const pages = [
  ["Discover", Compass],
  ["Library", LibraryBig],
  ["Downloads", CloudDownload],
  ["Settings", Settings2],
] as const;

export type Page = (typeof pages)[number][0];
export function useNavigation() {
  const [page, go] = useState<Page>("Discover"),
    [showHistory, setHistory] = useState(false),
    [id, open] = useState<string>();
  const returnTo = useRef<string | undefined>(undefined);
  useLayoutEffect(() => {
    if (id || !returnTo.current) return;
    const target = Array.from(
      document.querySelectorAll<HTMLButtonElement>("[data-details]"),
    ).find((button) => button.dataset.details === returnTo.current);
    (
      target ??
      document.querySelector<HTMLButtonElement>('nav [aria-current="page"]')
    )?.focus();
    returnTo.current = undefined;
  }, [id]);

  function navigate(next: Page, history = false) {
    setHistory(history);
    go(next);
    open(undefined);
    document.documentElement.scrollTop = 0;
  }
  function back(key: string) {
    returnTo.current = key;
    open(undefined);
  }
  return {
    page,
    showHistory,
    id,
    open,
    back,
    navigate,
    downloads: (history: boolean) => navigate("Downloads", history),
  };
}
export function Shell({
  nav,
  profile,
  account,
  refresh,
  busy,
  status,
  detail,
  banners,
  downloads,
  settings,
  toolbar,
  children,
}: {
  nav: ReturnType<typeof useNavigation>;
  profile?: string;
  account?: ReactNode;
  refresh: () => void;
  busy: boolean;
  status: string;
  detail?: boolean;
  banners?: ReactNode;
  downloads: ReactNode;
  settings: ReactNode;
  toolbar?: ReactNode;
  children: ReactNode;
}) {
  const { page } = nav;
  return (
    <>
      <header>
        <div className="frame bar">
          <div className="brand">
            <img src={mark} width="34" height="34" alt="" />
            MG Launcher
          </div>
          <nav>
            {pages.map(([label, Icon]) => (
              <button
                key={label}
                onClick={() => {
                  nav.navigate(label);
                }}
                aria-current={page === label ? "page" : undefined}
              >
                <Icon size={17} />
                {label}
              </button>
            ))}
          </nav>
          {account}
          {profile && <span className="profile">{profile}</span>}
        </div>
      </header>
      <main className="frame">
        {banners}
        {!detail && (
          <div className="title">
            <h1>
              {page === "Settings" && !profile ? "Launcher settings" : page}
            </h1>
            <button
              onClick={refresh}
              disabled={busy}
              aria-label="Refresh catalog"
              className="status"
            >
              <RefreshCw className={busy ? "animate-spin" : ""} size={15} />
              <span role="status">{status}</span>
            </button>
          </div>
        )}
        {toolbar}
        {page === "Downloads"
          ? downloads
          : page === "Settings"
            ? settings
            : children}
      </main>
    </>
  );
}
