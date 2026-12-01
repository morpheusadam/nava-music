import '@fontsource/inter/400.css';
import '@fontsource/inter/500.css';
import '@fontsource/inter/600.css';
import '@fontsource/inter/700.css';
import '@fontsource/vazirmatn/400.css';
import '@fontsource/vazirmatn/600.css';
import '@fontsource/righteous/400.css';
import '@fontsource/outfit/latin-500.css';
import '@fontsource/outfit/latin-600.css';
import '@fontsource/outfit/latin-700.css';
import '@fontsource/outfit/latin-800.css';
import './app.css';
import { mount } from 'svelte';
import App from './App.svelte';
import { api } from './lib/api';

// Forward uncaught UI errors to the backend log (nava.log) so blank views can be diagnosed.
window.addEventListener('error', (e) => api.log('error', `ui error: ${e.message} @ ${e.filename}:${e.lineno}:${e.colno} ${(e.error as Error | undefined)?.stack ?? ''}`.slice(0, 2000)));
window.addEventListener('unhandledrejection', (e) => {
  const r = e.reason as Error | string | undefined;
  api.log('error', `ui unhandled rejection: ${typeof r === 'string' ? r : r?.stack ?? r?.message ?? String(r)}`.slice(0, 2000));
});
const app = mount(App, { target: document.getElementById('app')! });

export default app;
