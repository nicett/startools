export function formatTokens(value: number): string {
  return new Intl.NumberFormat("en-US").format(value);
}

export function formatUsd(value: number): string {
  return `$${value.toFixed(4)}`;
}
