// Global toggle functions (needed for onclick handlers in HTML)
function toggleSidebar() {
  const sidebar = document.getElementById("sidebar")
  sidebar.classList.toggle("show")
}

function toggleTOC() {
  const tocSidebar = document.getElementById("toc-sidebar")
  tocSidebar.classList.toggle("show")
}

function toggleCategory(categoryId) {
  const categoryPosts = document.getElementById("category-" + categoryId)
  const categoryHeader = document.querySelector(`[data-category-id="${categoryId}"]`)

  if (categoryPosts && categoryHeader) {
    categoryPosts.classList.toggle("collapsed")
    categoryHeader.classList.toggle("collapsed")
  }
}

// Application initialization
class BlogTemplate {
  constructor() {
    this.toc = null
    this.sidebar = null
    this.init()
  }

  init() {
    // Wait for DOM to be ready
    if (document.readyState === "loading") {
      document.addEventListener("DOMContentLoaded", () => this.initializeComponents())
    } else {
      this.initializeComponents()
    }
  }

  initializeComponents() {
    // Initialize syntax highlighting
    const hljs = window.hljs // Declare hljs variable
    if (typeof hljs !== "undefined") {
      hljs.highlightAll()
    }

    // Initialize components
    const TableOfContents = window.TableOfContents // Declare TableOfContents variable
    const Sidebar = window.Sidebar // Declare Sidebar variable
    this.toc = new TableOfContents()
    this.sidebar = new Sidebar()

    console.log("Blog template initialized successfully")
  }
}

// Start the application
new BlogTemplate()

