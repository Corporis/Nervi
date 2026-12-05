// `rstest.setup.ts` extends `expect` with the jest-dom matchers; this gives
// them their types under rstest, as jest-dom's own vitest.d.ts does for vitest.
import type { TestingLibraryMatchers } from '@testing-library/jest-dom/matchers';

declare module '@rstest/core' {
  interface Assertion<T = any> extends TestingLibraryMatchers<any, T> {}
}
