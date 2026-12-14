import {EditorView, basicSetup} from 'codemirror';
import {EditorState} from '@codemirror/state';
import {keymap} from '@codemirror/view';
import {indentWithTab, insertTab, undo, redo} from '@codemirror/commands';
import {openSearchPanel} from '@codemirror/search';
import {oneDark} from '@codemirror/theme-one-dark';
import {javascript} from '@codemirror/lang-javascript';
import {python} from '@codemirror/lang-python';
import {rust} from '@codemirror/lang-rust';
import {html} from '@codemirror/lang-html';
import {css} from '@codemirror/lang-css';
import {json} from '@codemirror/lang-json';
import {markdown} from '@codemirror/lang-markdown';
import {Terminal} from '@xterm/xterm';
import {FitAddon} from '@xterm/addon-fit';

const langs = {
  js: javascript, mjs: javascript, jsx: () => javascript({jsx: true}),
  ts: () => javascript({typescript: true}), tsx: () => javascript({jsx: true, typescript: true}),
  py: python, rs: rust, html, css, json, md: markdown,
};

export function editor(parent, onSave) {
  const view = new EditorView({parent});
  const create = (doc, path) => {
    const lang = langs[path.split('.').pop()];
    return EditorState.create({doc, extensions: [
      basicSetup, oneDark, lang ? lang() : [],
      keymap.of([indentWithTab, {key: 'Mod-s', preventDefault: true, run: () => (onSave(), true)}]),
    ]});
  };
  return {
    create,
    // Tiap tab menyimpan state sendiri, jadi undo dan kursor tidak hilang.
    show: state => view.setState(state),
    state: () => view.state,
    search: () => openSearchPanel(view),
    key(k) {
      if (k === 'undo') undo(view);
      else if (k === 'redo') redo(view);
      else if (k === 'Tab') insertTab(view);
      else view.dispatch(view.state.replaceSelection(k), {scrollIntoView: true});
      view.focus();
    },
  };
}

export function terminal(parent, onData) {
  const term = new Terminal({
    fontSize: 13, cursorBlink: true,
    theme: {background: '#0b0d12', foreground: '#e7eaf0', cursor: '#7c9cff'},
  });
  const fit = new FitAddon();
  term.loadAddon(fit);
  term.open(parent);
  term.onData(onData);
  return {term, fit: () => fit.fit()};
}
