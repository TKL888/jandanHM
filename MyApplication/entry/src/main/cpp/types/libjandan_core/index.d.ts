/**
 * Type declarations for libjandan_core.so (mirrors DevEco's native template).
 * `init` must be called once with the UIAbility filesDir before any `call`.
 * `call` resolves to the JSON envelope produced by the Rust core.
 */
export const init: (dataDir: string) => boolean;
export const call: (method: string, paramsJson: string) => Promise<string>;
