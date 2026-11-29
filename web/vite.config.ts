import { defineConfig } from 'vite'

export default defineConfig({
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