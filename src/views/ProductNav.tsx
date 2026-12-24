import type { Ref } from "react";
import { ArrowLeft } from "lucide-react";
import { Button } from "../components/ui/button";
export function ProductNav({
  back,
  backButton,
  name,
  installed,
}: {
  back: () => void;
  backButton?: Ref<HTMLButtonElement>;
  name: string;
  installed?: string | null;
}) {
  return (
    <div className="product-nav">
      <Button
        ref={backButton}
        autoFocus
        variant="ghost"
        className="pl-0"
        onClick={back}
      >
        <ArrowLeft size={16} />
        Back
      </Button>
      <strong>{name}</strong>
      {installed && <span>Installed · {installed}</span>}
    </div>
  );
}
