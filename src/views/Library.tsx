import { UpdateAll } from "./UpdateAll";
import { QuickAction, Status, update } from "./QuickAction";
import { useRef, useState } from "react";
import { Search } from "lucide-react";
import { category, type Browse } from "../bridge/models";
import { Artwork } from "../components/Artwork";
import { Button } from "../components/ui/button";
import { Favorite } from "./Discover";
export function Library(browse: Browse) {
  const { products, open, favorite } = browse;
  const field = useRef<HTMLInputElement>(null);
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
            ref={field}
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
      <UpdateAll browse={browse} />
      {!visible.length && (
        <div className="empty">
          <span role="status">
            {query.trim()
              ? "No results for “" + query.trim() + "”"
              : "No products match these filters."}
          </span>
          <Button
            variant="outline"
            onClick={() => {
              set([]);
              search("");
              select("");
              field.current?.focus();
            }}
          >
            Clear filters
          </Button>
        </div>
      )}
      {visible.map((p) => (
        <div key={p.id} className="row" data-product={p.id}>
          <button data-details={p.id} onClick={() => open(p.id)}>
            <span className="mini">
              <Artwork product={p} />
            </span>
            <span>
              <strong>{p.name}</strong>
              <small>{category[p.category]}</small>
            </span>
          </button>
          <div className="version-cell">
            <Status offline={browse.offline} p={p} />
            {p.pin && <span>Pinned · {p.pin}</span>}
          </div>
          <div className="row-actions">
            <QuickAction p={p} browse={browse} />
          </div>
          <Favorite p={p} click={favorite} />
        </div>
      ))}
    </>
  );
}
