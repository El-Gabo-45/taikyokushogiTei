import { readFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { defineConfig } from 'vite'
import type { Plugin } from 'vite'

const wasmScreenshot = fileURLToPath(
  new URL('../docs/screenshots/full-view.png', import.meta.url),
)

/** Keep the documented WASM interface screenshot in every Vite build. */
function preserveWasmScreenshot(): Plugin {
  return {
    name: 'preserve-wasm-screenshot',
    generateBundle() {
      this.emitFile({
        type: 'asset',
        fileName: 'screenshots/full-view.png',
        source: readFileSync(wasmScreenshot),
      })
    },
  }
}

export default defineConfig({
  plugins: [preserveWasmScreenshot()],
  // Relative asset URLs work both from the local server and from a
  // GitHub Pages project site mounted under /<repo>/.
  base: './',
  build: {
    // Keep the shipped bundle readable instead of minified.
    minify: false
  },
  server: {
    port: 5000,
    proxy: {
      '/api': 'http://localhost:8000'
    }
  }
})
