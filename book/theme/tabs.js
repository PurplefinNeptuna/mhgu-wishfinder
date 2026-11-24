// Shows a C++ block and the Rust block right after it as two tabs. One choice applies to every
// group, and the book remembers it. Without this script, both blocks show with their labels.
(function () {
    'use strict';
    const KEY = 'wishfinder-book-language';
    const groups = [];
    let language = 'cpp';
    try {
        language = localStorage.getItem(KEY) || language;
    } catch (e) {
        // Storage can be blocked (private windows, some file:// setups). C++ stays the default.
    }

    function choose(id) {
        language = id;
        try {
            localStorage.setItem(KEY, id);
        } catch (e) {
            // Not remembered, but this page still switches.
        }
        for (const group of groups) {
            for (const [lang, pre] of Object.entries(group.panes)) {
                pre.classList.toggle('lang-off', lang !== id);
            }
            for (const button of group.bar.children) {
                const on = button.dataset.lang === id;
                button.classList.toggle('active', on);
                button.setAttribute('aria-selected', String(on));
            }
        }
    }

    for (const code of document.querySelectorAll('.content pre > code.language-cpp')) {
        const cpp = code.parentElement;
        const rust = cpp.nextElementSibling;
        if (!rust || rust.tagName !== 'PRE' || !rust.querySelector(':scope > code.language-rust')) {
            continue;
        }
        const box = document.createElement('div');
        box.className = 'lang-tabs';
        const bar = document.createElement('div');
        bar.className = 'lang-tab-bar';
        bar.setAttribute('role', 'tablist');
        for (const [id, label] of [['cpp', 'C++'], ['rust', 'Rust']]) {
            const button = document.createElement('button');
            button.type = 'button';
            button.textContent = label;
            button.dataset.lang = id;
            button.setAttribute('role', 'tab');
            button.addEventListener('click', () => choose(id));
            bar.append(button);
        }
        cpp.before(box);
        box.append(bar, cpp, rust);
        groups.push({ bar, panes: { cpp, rust } });
    }
    if (groups.length) {
        choose(language === 'rust' ? 'rust' : 'cpp');
    }
})();
