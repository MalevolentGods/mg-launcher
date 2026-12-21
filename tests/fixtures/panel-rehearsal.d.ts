export function drive(
  url: string,
  exercise: (signal: (step: string) => Promise<void>) => Promise<number>,
): Promise<void>;
