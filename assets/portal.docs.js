const filter = document.querySelector("input");
const endpoints = document.querySelectorAll("li");
const empty = document.querySelector('[role="status"]');

function applyFilter() {
  const query = filter.value.trim().toLowerCase();
  let found = false;
  for (const item of endpoints) {
    item.hidden = !item.textContent.toLowerCase().includes(query);
    if (!item.hidden) found = true;
  }
  empty.hidden = found;
}

filter.hidden = false;
filter.addEventListener("input", applyFilter);
applyFilter();
