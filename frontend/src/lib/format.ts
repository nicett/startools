export function formatTokens(value: number): string {
  return new Intl.NumberFormat("en-US").format(value);
}

const usdFormatter = new Intl.NumberFormat("en-US", {
  style: "currency",
  currency: "USD",
  minimumFractionDigits: 4,
  maximumFractionDigits: 4,
});

export function formatUsd(value: number): string {
  return usdFormatter.format(value);
}
