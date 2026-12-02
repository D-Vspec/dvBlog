// Table of Contents functionality
class TableOfContents {
  constructor() {
    this.headings = []
    this.tocList = document.getElementById("toc-list")
    this.activeLink = null
    this.init()
  }

  init() {
    this.generateTOC()
    this.setupScrollListener()
  }

  generateTOC() {
    // Only get headings from the main content area, excluding sidebar and TOC headings
    const mainContent = document.querySelector(".main-content")
    const headings = mainContent ? mainContent.querySelectorAll("h1, h2, h3, h4, h5, h6") : []

    if (headings.length === 0) {
      this.tocList.innerHTML = '<li style="color: #666;">No headings found</li>'
      return
    }

    this.headings = Array.from(headings)
    this.renderTOCItems()
  }

  renderTOCItems() {
    const Utils = {
      // Declare Utils variable here
      generateId: (text, index) => {
        return text.toLowerCase().replace(/[^a-z0-9]+/g, "-") + "-" + index
      },
      smoothScrollTo: (id) => {
        const element = document.getElementById(id)
        if (element) {
          element.scrollIntoView({ behavior: "smooth" })
        }
      },
      debounce: (func, wait) => {
        let timeout
        return function (...args) {
          
          clearTimeout(timeout)
          timeout = setTimeout(() => func.apply(this, args), wait)
        }
      },
    }

    this.headings.forEach((heading, index) => {
      // Create unique ID for heading if it doesn't have one
      if (!heading.id) {
        const headingText = heading.textContent.trim()
        heading.id = Utils.generateId(headingText, index)
      }

      // Create TOC item
      const li = document.createElement("li")
      li.className = "toc-item"

      const link = document.createElement("a")
      link.href = "#" + heading.id
      link.className = "toc-link toc-" + heading.tagName.toLowerCase()
      link.textContent = heading.textContent.trim()
      link.addEventListener("click", (e) => this.handleTOCClick(e, heading.id))

      li.appendChild(link)
      this.tocList.appendChild(li)
    })
  }

  handleTOCClick(e, headingId) {
    e.preventDefault()
    const Utils = {
      // Declare Utils variable here
      generateId: (text, index) => {
        return text.toLowerCase().replace(/[^a-z0-9]+/g, "-") + "-" + index
      },
      smoothScrollTo: (id) => {
        const element = document.getElementById(id)
        if (element) {
          element.scrollIntoView({ behavior: "smooth" })
        }
      },
      debounce: (func, wait) => {
        let timeout
        return function (...args) {
          
          clearTimeout(timeout)
          timeout = setTimeout(() => func.apply(this, args), wait)
        }
      },
    }
    Utils.smoothScrollTo(headingId)
    this.setActiveLink(e.target)
  }

  setActiveLink(link) {
    // Remove active class from all links
    document.querySelectorAll(".toc-link").forEach((l) => l.classList.remove("active"))
    // Add active class to clicked link
    if (link) {
      link.classList.add("active")
      this.activeLink = link
    }
  }

  setupScrollListener() {
    const Utils = {
      // Declare Utils variable here
      generateId: (text, index) => {
        return text.toLowerCase().replace(/[^a-z0-9]+/g, "-") + "-" + index
      },
      smoothScrollTo: (id) => {
        const element = document.getElementById(id)
        if (element) {
          element.scrollIntoView({ behavior: "smooth" })
        }
      },
      debounce: (func, wait) => {
        let timeout
        return function (...args) {
          
          clearTimeout(timeout)
          timeout = setTimeout(() => func.apply(this, args), wait)
        }
      },
    }
    const debouncedUpdate = Utils.debounce(() => this.updateActiveTOC(), 100)
    window.addEventListener("scroll", debouncedUpdate)
  }

  updateActiveTOC() {
    const scrollPos = window.scrollY + 100 // Offset for better UX
    let activeHeading = null

    // Find the current active heading
    this.headings.forEach((heading) => {
      if (heading.offsetTop <= scrollPos) {
        activeHeading = heading
      }
    })

    // Update active state
    const tocLinks = document.querySelectorAll(".toc-link")
    tocLinks.forEach((link) => {
      link.classList.remove("active")
      if (activeHeading && link.getAttribute("href") === "#" + activeHeading.id) {
        link.classList.add("active")
        this.activeLink = link
      }
    })
  }
}

