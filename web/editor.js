import {EditorView, basicSetup} from 'codemirror';
import {EditorState} from '@codemirror/state';
import {keymap} from '@codemirror/view';
import {indentWithTab, insertTab, undo, redo} from '@codemirror/commands';
import {oneDark} from '@codemirror/theme-one-dark';
import {javascript} from '@codemirror/lang-javascript';
import {python} from '@codemirror/lang-python';
import {rust} from '@codemirror/lang-rust';
import {html} from '@codemirror/lang-html';
import {css} from '@codemirror/lang-css';
import {json} from '@codemirror/lang-json';
import {markdown} from '@codemirror/lang-markdown';

const langs = {
  js: javascript, mjs: javascript, jsx: () => javascript({jsx: true}),
  ts: () => javascript({typescript: true}), tsx: () => javascript({jsx: true, typescript: true}),
  py: python, rs: rust, html, css, json, md: markdown,
};

export function editor(parent, onSave) {
  const view = new EditorView({parent});
  const set = (doc, path) => {
    const lang = langs[path.split('.').pop()];
    view.setState(EditorState.create({doc, extensions: [
      basicSetup, oneDark, lang ? lang() : [],
      keymap.of([indentWithTab, {key: 'Mod-s', preventDefault: true, run: () => (onSave(), true)}]),
    ]}));
  };
  set('', '');
  return {
    set,
    get: () => view.state.doc.toString(),
    key(k) {
      if (k === '↶') undo(view);
      else if (k === '↷') redo(view);
      else if (k === 'Tab') insertTab(view);
      else view.dispatch(view.state.replaceSelection(k), {scrollIntoView: true});
      view.focus();
    },
  };
}
