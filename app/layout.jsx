import '../game/game.css';
import '../game/hud.css';
import '../game/menu.css';
import { NAME } from '../game/name.js';

export const metadata = { title: NAME, description: 'Toshkent boʻylab onlayn haydash oʻyini' };
export const viewport = { width: 'device-width', initialScale: 1 };

export default function Layout({ children }) {
  return (
    <html lang="uz" style={{ height: '100%' }}>
      <head>
        <link rel="stylesheet" href="https://fonts.googleapis.com/css2?family=Golos+Text:wght@400;600&family=Oswald:wght@400..600&family=Unbounded:wght@700&display=swap" />
      </head>
      <body style={{ height: '100%', margin: 0 }}>{children}</body>
    </html>
  );
}
