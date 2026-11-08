import '@testing-library/jest-dom/vitest'
import { vi } from 'vitest'

// The Tauri runtime is not present under jsdom; tests that need commands mock
// `@tauri-apps/api/core` explicitly. This default keeps accidental real
// invocations loud instead of silently "working".
vi.mock('@tauri-apps/api/core', () => ({
  invoke: vi.fn(() => Promise.reject(new Error('Tauri runtime is not available in tests'))),
}))

// jsdom does not implement clipboard APIs.
if (!('clipboard' in navigator)) {
  Object.defineProperty(navigator, 'clipboard', {
    value: { writeText: vi.fn(() => Promise.resolve()) },
  })
}

// jsdom does not implement matchMedia (used by the theme hook).
if (!window.matchMedia) {
  window.matchMedia = vi.fn().mockImplementation((query: string) => ({
    matches: false,
    media: query,
    onchange: null,
    addListener: vi.fn(),
    removeListener: vi.fn(),
    addEventListener: vi.fn(),
    removeEventListener: vi.fn(),
    dispatchEvent: () => false,
  })) as unknown as typeof window.matchMedia
}
