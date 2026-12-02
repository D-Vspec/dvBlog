// Sidebar functionality
class Sidebar {
  constructor() {
    this.sidebar = document.getElementById("sidebar")
    this.tocSidebar = document.getElementById("toc-sidebar")
    this.currentPage = "{{CURRENT_PAGE}}" // This would be replaced by template engine
    this.init()
  }

  init() {
    this.expandCurrentPageCategory()
    this.setupEventListeners()
    this.setupCategoryToggles()
  }

  expandCurrentPageCategory() {
    const navLinks = document.querySelectorAll(".nav-link")

    navLinks.forEach((link) => {
      const href = link.getAttribute("href")
      if (href && href.substring(1) === this.currentPage) {
        // Find and expand the parent category
        const categoryPosts = link.closest(".category-posts")
        if (categoryPosts && categoryPosts.classList.contains("collapsed")) {
          const categoryId = categoryPosts.id.replace("category-", "")
          this.toggleCategory(categoryId)
        }
      }
    })
  }

  setupCategoryToggles() {
    // Add click listeners to category headers
    document.querySelectorAll(".category-header").forEach((header) => {
      header.addEventListener("click", (e) => {
        const categoryId = e.target.getAttribute("data-category-id")
        if (categoryId) {
          this.toggleCategory(categoryId)
        }
      })
    })
  }

  toggleCategory(categoryId) {
    const categoryPosts = document.getElementById("category-" + categoryId)
    const categoryHeader = document.querySelector(`[data-category-id="${categoryId}"]`)

    if (categoryPosts && categoryHeader) {
      categoryPosts.classList.toggle("collapsed")
      categoryHeader.classList.toggle("collapsed")
    }
  }

  setupEventListeners() {
    // Close sidebars when clicking outside on mobile
    document.addEventListener("click", (event) => {
      this.handleOutsideClick(event)
    })

    // Handle window resize
    window.addEventListener("resize", () => {
      this.handleResize()
    })
  }

  handleOutsideClick(event) {
    const toggle = document.querySelector(".sidebar-toggle")
    const tocToggle = document.querySelector(".toc-toggle")

    if (window.innerWidth <= 768) {
      if (!this.sidebar.contains(event.target) && !toggle.contains(event.target)) {
        this.sidebar.classList.remove("show")
      }
    }

    if (window.innerWidth <= 1024) {
      if (!this.tocSidebar.contains(event.target) && !tocToggle.contains(event.target)) {
        this.tocSidebar.classList.remove("show")
      }
    }
  }

  handleResize() {
    // Close mobile sidebars when resizing to desktop
    if (window.innerWidth > 768) {
      this.sidebar.classList.remove("show")
    }
    if (window.innerWidth > 1024) {
      this.tocSidebar.classList.remove("show")
    }
  }
}

