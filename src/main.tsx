import React from 'react';
import ReactDOM from 'react-dom/client';
import App from './app/App';
import logoUrl from '../assets/logo.svg';
import './styles/global.css';

const favicon =
  document.querySelector<HTMLLinkElement>('link[rel~="icon"]') ?? document.createElement('link');
favicon.rel = 'icon';
favicon.type = 'image/svg+xml';
favicon.href = logoUrl;
if (!favicon.parentElement) document.head.appendChild(favicon);

ReactDOM.createRoot(document.getElementById('root')!).render(
  <React.StrictMode>
    <App />
  </React.StrictMode>,
);
