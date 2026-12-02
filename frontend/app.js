import { BACKEND_URL } from '/config.js';

const sidebar      = document.getElementById("sidebar");
const sidebarClose = document.getElementById("sidebar-close");
const sidebarToggle= document.getElementById("sidebar-toggle");
const overlay      = document.getElementById("sidebar-overlay");
const postList     = document.getElementById("post-list");
const tags         = document.getElementById("tags");
const sectionNav   = document.getElementById("section-nav");
const content      = document.getElementById("content");
const main         = document.getElementById("main");

const searchInput  = document.getElementById("search-input");
const aboutMeBtn   = document.getElementById("about-me-btn");
const leafeon      = document.querySelector(".sidebar-leafeon");

let currentPostId  = null;

searchInput.addEventListener("input", () => {
  const q = searchInput.value.toLowerCase();
  document.querySelectorAll(".post-list li").forEach((li) => {
    const matches = li.textContent.toLowerCase().includes(q);
    li.style.display = matches ? "" : "none";
  });
});

function isMobile() {
  return window.innerWidth <= 768;
}

function openSidebar() {
  if (isMobile()) {
    sidebar.classList.add("open");
    overlay.classList.add("visible");
  } else {
    sidebar.classList.remove("collapsed");
    main.classList.remove("expanded");
  }
}

function closeSidebar() {
  if (isMobile()) {
    sidebar.classList.remove("open");
    overlay.classList.remove("visible");
  } else {
    sidebar.classList.add("collapsed");
    main.classList.add("expanded");
  }
}

function toggleSidebar() {
  if (isMobile()) {
    sidebar.classList.contains("open") ? closeSidebar() : openSidebar();
  } else {
    sidebar.classList.contains("collapsed") ? openSidebar() : closeSidebar();
  }
}

sidebarToggle.addEventListener("click", toggleSidebar);
sidebarClose.addEventListener("click", closeSidebar);
overlay.addEventListener("click", closeSidebar);
aboutMeBtn.addEventListener("click", () => loadAboutMe());
leafeon.addEventListener("click", () => { loadAboutMe(); if (isMobile()) closeSidebar(); });

// "aboutMe" -> "About Me", "dsa/two_sum" -> "Two Sum"
function formatLabel(id) {
  return id.split("/").pop()
    .replace(/([a-z0-9])([A-Z])/g, "$1 $2")
    .replace(/[_-]+/g, " ")
    .replace(/\b\w/g, (c) => c.toUpperCase());
}

function buildPostList(posts) {
  postList.innerHTML = "";
  posts.map((p) => p.id).forEach((filename) => {
    const li = document.createElement("li");
    li.textContent = formatLabel(filename);
    li.dataset.id = filename;
    li.addEventListener("click", () => {
      loadPost(filename);
      if (isMobile()) closeSidebar();
    });
    postList.appendChild(li);
  });
}

function buildTags(post) {
  tags.innerHTML = "";
  (post.tags || []).forEach((tag, i) => {
    if (i > 0) {
      const sep = document.createElement("span");
      sep.className = "tag-sep";
      sep.textContent = "/";
      tags.appendChild(sep);
    }
    const span = document.createElement("span");
    span.className = "tag";
    span.textContent = "#" + tag;
    tags.appendChild(span);
  });
}

function buildSectionNav(post) {
  sectionNav.innerHTML = "";
  post.sections.forEach((section, i) => {
    if (!section.heading) return;
    const a = document.createElement("a");
    a.href = `#section-${i}`;
    a.textContent = section.heading;
    a.dataset.index = i;
    a.addEventListener("click", (e) => {
      e.preventDefault();
      const el = document.getElementById(`section-${i}`);
      if (el) {
        const top = el.getBoundingClientRect().top + window.scrollY - parseInt(getComputedStyle(document.documentElement).getPropertyValue('--topbar-h')) - 12;
        window.scrollTo({ top, behavior: "smooth" });
      }
    });
    sectionNav.appendChild(a);
  });
  updateActiveSection();
}

function updateActiveSection() {
  const headings = document.querySelectorAll("#content h2[id^='section-']");
  const navLinks = document.querySelectorAll(".section-nav a");
  if (!headings.length) return;

  let activeIndex = 0;
  headings.forEach((h, i) => {
    if (h.getBoundingClientRect().top <= 90) activeIndex = i;
  });

  navLinks.forEach((a, i) => {
    a.classList.toggle("active", i === activeIndex);
  });
}

window.addEventListener("scroll", updateActiveSection, { passive: true });

async function loadPost(filename) {
  currentPostId = filename;

  document.querySelectorAll(".post-list li").forEach((li) => {
    li.classList.toggle("active", li.dataset.id === filename);
  });

  try {
    const post = await fetchPost(filename);

    let html = `<h1>${post.title}</h1>`;
    html += `<div class="post-meta">${post.date}</div>`;

    post.sections.forEach((section, i) => {
      if (section.heading) html += `<h2 id="section-${i}">${section.heading}</h2>`;
      html += section.body;
    });

    content.style.animation = "none";
    void content.offsetHeight;
    content.style.animation = "";
    content.innerHTML = html;

    document.querySelectorAll("#content pre code").forEach((block) => {
      hljs.highlightElement(block);
    });

    document.querySelectorAll("#content table").forEach((table) => {
      if (!table.parentElement.classList.contains("table-wrapper")) {
        const wrapper = document.createElement("div");
        wrapper.className = "table-wrapper";
        table.parentElement.insertBefore(wrapper, table);
        wrapper.appendChild(table);
      }
    });

    document.querySelectorAll("#content .math").forEach((el) => {
      const displayMode = el.classList.contains("math-display");
      try {
        katex.render(el.textContent, el, { displayMode, throwOnError: false });
      } catch (e) {
        console.warn("KaTeX render error:", e);
      }
    });

    buildTags(post);
    buildSectionNav(post);

    window.scrollTo({ top: 0, behavior: "smooth" });
  } catch (err) {
    console.error(`Failed to load post "${filename}":`, err);
    content.innerHTML = `<p>The post you're trying access doesn't exist. Try checking the sidebar on the left.</p>`;
  }
}

async function fetchPostList() {
  const res = await fetch(`${BACKEND_URL}/posts`);
  if (!res.ok) throw new Error(`Failed to fetch post list: ${res.status}`);
  return res.json(); // [{ id, title, date, excerpt, image }], newest first
}

async function fetchPost(filename) {
  const res = await fetch(`${BACKEND_URL}/posts/${filename}`);
  if (!res.ok) throw new Error(`Failed to fetch post "${filename}": ${res.status}`);
  return res.json(); // Post object
}

async function loadAboutMe() {
  try {
    const post = await fetchPost("aboutMe");

    let html = `<h1>${post.title}</h1>`;
    if (post.date) html += `<div class="post-meta">${post.date}</div>`;

    (post.sections || []).forEach((section, i) => {
      if (section.heading) html += `<h2 id="section-${i}">${section.heading}</h2>`;
      html += section.body;
    });

    content.style.animation = "none";
    void content.offsetHeight;
    content.style.animation = "";
    content.innerHTML = html;

    document.querySelectorAll("#content pre code").forEach((block) => {
      hljs.highlightElement(block);
    });

    document.querySelectorAll("#content table").forEach((table) => {
      if (!table.parentElement.classList.contains("table-wrapper")) {
        const wrapper = document.createElement("div");
        wrapper.className = "table-wrapper";
        table.parentElement.insertBefore(wrapper, table);
        wrapper.appendChild(table);
      }
    });

    document.querySelectorAll("#content .math").forEach((el) => {
      const displayMode = el.classList.contains("math-display");
      try {
        katex.render(el.textContent, el, { displayMode, throwOnError: false });
      } catch (e) {
        console.warn("KaTeX render error:", e);
      }
    });

    buildTags(post);
    buildSectionNav(post);

    window.scrollTo({ top: 0, behavior: "smooth" });
  } catch (err) {
    console.error("Failed to load about me:", err);
    showWelcomePage();
  }
}

// Home page: vertical list of posts, newest first (date, linked title, excerpt, optional image).
function showHome(posts) {
  currentPostId = null;
  tags.innerHTML = "";
  sectionNav.innerHTML = "";
  document.querySelectorAll(".post-list li").forEach((li) => li.classList.remove("active"));

  const list = document.createElement("div");
  list.className = "home-list";
  posts.filter((p) => p.id !== "aboutMe").forEach((p) => {
    const href = "/" + p.id;
    const row = document.createElement("article");
    row.className = "home-post";

    const text = document.createElement("div");
    text.className = "home-post-text";
    if (p.date) {
      const date = document.createElement("div");
      date.className = "home-post-date";
      date.textContent = p.date;
      text.appendChild(date);
    }
    const title = document.createElement("h2");
    title.className = "home-post-title";
    const link = document.createElement("a");
    link.href = href;
    link.innerHTML = p.title; // title may contain inline HTML (e.g. <code>), same as post pages
    title.appendChild(link);
    text.appendChild(title);
    if (p.excerpt) {
      const excerpt = document.createElement("p");
      excerpt.className = "home-post-excerpt";
      excerpt.textContent = p.excerpt;
      text.appendChild(excerpt);
    }
    row.appendChild(text);

    if (p.image) {
      const imgLink = document.createElement("a");
      imgLink.className = "home-post-image";
      imgLink.href = href;
      imgLink.tabIndex = -1;
      const img = document.createElement("img");
      img.src = p.image;
      img.alt = "";
      img.loading = "lazy";
      imgLink.appendChild(img);
      row.appendChild(imgLink);
    }
    list.appendChild(row);
  });

  content.innerHTML = "";
  content.appendChild(list);
  window.scrollTo({ top: 0 });
}

function showWelcomePage() {
  tags.innerHTML = "";
  sectionNav.innerHTML = "";
  content.innerHTML = `
    <div class="welcome">
      <div class="welcome-icon">🌿</div>
      <h1 class="welcome-title">Welcome to Dv Blogs</h1>
      <p class="welcome-sub">A quiet place for notes, ideas, and write-ups.</p>
      <p class="welcome-hint">← Pick a post from the sidebar to get started.</p>
    </div>
  `;
}

async function init() {
  let posts = null;
  try {
    posts = await fetchPostList();
    buildPostList(posts);
  } catch (err) {
    console.error("Failed to load post list:", err);
  }

  const slug = window.location.pathname.replace(/^\/+|\/+$/g, "");
  if (slug) {
    await loadPost(slug);
  } else if (posts) {
    showHome(posts);
  } else {
    showWelcomePage();
  }
}

init().catch(console.error);
