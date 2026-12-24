import { mount } from 'svelte';
import App from './App.svelte';
import { locale } from './lib/i18n/index.svelte';
import { applyTheme } from './lib/prefs.svelte';
import './styles/base.css';
import './styles/piste.css';
import './styles/month.css';
import './styles/entry.css';
import './styles/review.css';
import './styles/analytics.css';
import './styles/categories.css';
import './styles/investments.css';
import './styles/cards.css';

document.documentElement.lang = locale();
applyTheme();

const target = document.getElementById('app');
if (!target) throw new Error('#app not found');

export default mount(App, { target });
