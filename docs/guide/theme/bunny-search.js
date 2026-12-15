// The "Search the Guide" box in the sidebar drives mdBook's own search:
// results appear as you type, searched on your computer, nothing is sent
// anywhere. Without JavaScript the box does nothing, like the rest of
// mdBook's search.
(function () {
    const box = document.getElementById('bunny-search-box');
    const bar = document.getElementById('mdbook-searchbar');
    const wrap = document.getElementById('mdbook-search-wrapper');
    const toggle = document.getElementById('mdbook-search-toggle');
    if (!box || !bar || !wrap || !toggle) return;

    function run() {
        if (wrap.classList.contains('hidden')) {
            toggle.click(); // opens the results and loads the search index
        }
        bar.value = box.value;
        bar.dispatchEvent(new KeyboardEvent('keyup'));
        box.focus();
    }
    let timer = null;
    box.addEventListener('input', function () {
        clearTimeout(timer);
        timer = setTimeout(run, 150);
    });
    box.addEventListener('keydown', function (e) {
        if (e.key === 'Enter') { e.preventDefault(); run(); }
        if (e.key === 'Escape' && !wrap.classList.contains('hidden')) {
            box.value = '';
            toggle.click();
        }
    });
    // Coming back with ?search=…: show the words in the box too.
    const q = new URLSearchParams(location.search).get('search');
    if (q) box.value = q;
})();
