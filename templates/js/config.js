// Configuration object for the blog template
const BlogConfig = {
  // Scroll offset for TOC active state detection
  scrollOffset: 100,

  // Debounce delay for scroll events (ms)
  scrollDebounceDelay: 100,

  // Animation durations
  animations: {
    categoryToggle: 300,
    sidebarSlide: 300,
  },

  // Breakpoints for responsive design
  breakpoints: {
    mobile: 768,
    tablet: 1024,
  },

  // Theme colors (could be used for dynamic theming)
  colors: {
    primary: "#4285f4",
    primaryHover: "#1a73e8",
    background: "#000000",
    surface: "#111111",
    border: "#333333",
    text: "#ffffff",
    textMuted: "#666666",
  },

  // Feature flags
  features: {
    smoothScroll: true,
    autoExpandCurrentCategory: true,
    highlightActiveHeading: true,
  },
}

