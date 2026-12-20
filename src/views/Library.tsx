import { useState } from "react";
import { Search } from "lucide-react";
import { category, type Browse, type ProductData } from "../bridge/models";
import { Artwork } from "../components/Artwork";
import { Button } from "../components/ui/button";
import { Favorite } from "./Discover";
function update(p: ProductData) {
  return (
    p.update ??
    (!!p.installed &&
      !!p.version &&
      p.version.localeCompare(p.installed, "en", { numeric: true }) > 0)
  );
}
export function Library({ products, open, favorite }: Browse) {
  const [query, search] = useState(""),
    [kind, select] = useState(""),
    [filters, set] = useState<string[]>([]);
  const visible = products.filter(
    (p) =>
      p.name.toLocaleLowerCase().includes(query.trim().toLocaleLowerCase()) &&
      (!kind || p.category === kind) &&
      filters.every((f) =>
        f === "Favorites"
          ? p.favorite
          : f === "Installed"
            ? p.installed
            : update(p),
      ),
  );
  return (
    <>
      <div className="filters">
        <label>
          <Search size={16} />
          <input
            type="search"
            aria-label="Search library"
            value={query}
            onChange={(e) => search(e.target.value)}
            placeholder="Search library"
          />
        </label>
        <select
          aria-label="Category"
          value={kind}
          onChange={(e) => select(e.target.value)}
        >
          <option value="">All categories</option>
          {Object.entries(category).map(([k, label]) => (
            <option key={k} value={k}>
              {label}
            </option>
          ))}
        </select>
        {["Favorites", "Installed", "Updates"].map((f) => (
          <Button
            key={f}
            variant="outline"
            aria-pressed={filters.includes(f)}
            onClick={() =>
              set(
                filters.includes(f)
                  ? filters.filter((x) => x !== f)
                  : [...filters, f],
              )
            }
          >
            {f}
          </Button>
        ))}
      </div>
      {!visible.length && (
        <div className="empty">
          No products match these filters.
          <Button
            variant="outline"
            onClick={() => {
              set([]);
              search("");
              select("");
            }}
          >
            Clear filters
          </Button>
        </div>
      )}
      {visible.map((p) => (
        <div key={p.id} className="row">
          <button onClick={() => open(p.id)}>
            <span className="mini">
              <Artwork product={p} />
            </span>
            <span>
              <strong>{p.name}</strong>
              <small>{category[p.category]}</small>
            </span>
          </button>
          <span>{p.installed ? "Installed · " + p.installed : p.version}</span>
          {p.health && p.health !== "ready" && p.health !== "absent" && (
            <span>{p.health}</span>
          )}
          {p.pin && <span>Pinned · {p.pin}</span>}
          {update(p) && <span>Update available</span>}
          <Favorite p={p} click={favorite} />
        </div>
      ))}
    </>
  );
}
