import { QuickAction, Status } from "./QuickAction";
import { ArrowUpRight, ArrowRight, Heart } from "lucide-react";
import { Button } from "../components/ui/button";
import { Artwork } from "../components/Artwork";
import { category, type Browse, type ProductData } from "../bridge/models";
export function Favorite({
  p,
  click,
}: {
  p: ProductData;
  click: Browse["favorite"];
}) {
  return (
    <Button
      size="icon"
      variant="ghost"
      aria-label={(p.favorite ? "Unfavorite " : "Favorite ") + p.name}
      aria-pressed={p.favorite}
      onClick={() => click(p)}
    >
      <Heart size={18} fill={p.favorite ? "currentColor" : "none"} />
    </Button>
  );
}
export function Discover(browse: Browse) {
  const { products, open, favorite } = browse;
  const [first, ...more] = [...products].sort(
    (a, b) => (a.featuredRank ?? Infinity) - (b.featuredRank ?? Infinity),
  );
  if (!first) return null;
  return (
    <>
      <section className="hero">
        <Artwork product={first} />
        <div className="hero-copy">
          <div className="eyebrow">
            <i /> Featured {category[first.category]} ·{" "}
            <Status offline={browse.offline} p={first} />
          </div>
          <h2>
            <button data-details={first.id} onClick={() => open(first.id)}>
              {first.name}
            </button>
          </h2>
          <p>{first.description}</p>
          <div className="flex gap-3 items-center">
            <QuickAction p={first} browse={browse} />
            <Button variant="outline" onClick={() => open(first.id)}>
              View details <ArrowRight size={17} />
            </Button>
            <Favorite p={first} click={favorite} />
          </div>
        </div>
      </section>
      {more.length > 0 && (
        <>
          <h2 className="subhead">More to discover</h2>
          <div className="more">
            {more.map((p) => (
              <button
                key={p.id}
                data-details={p.id}
                className="tile"
                onClick={() => open(p.id)}
              >
                <span className="thumbnail">
                  <Artwork product={p} />
                </span>
                <span className="tile-copy">
                  <small>{category[p.category]}</small>
                  <strong>{p.name}</strong>
                  <Status offline={browse.offline} p={p} />
                  <span>{p.description}</span>
                </span>
                <ArrowUpRight size={18} />
              </button>
            ))}
          </div>
        </>
      )}
    </>
  );
}
