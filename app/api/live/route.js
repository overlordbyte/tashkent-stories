export const dynamic = 'force-dynamic';

/** Where the browser finds the real-time service: LIVE_URL, on Vercel app/api/ws, else live/server.mjs on its own port. Works without a database too. */
export function GET() {
  const env = process.env;
  return Response.json({ url: env.LIVE_URL || (env.VERCEL ? '/api/ws' : null), port: Number(env.LIVE_PORT) || 3001 }, { headers: { 'Cache-Control': 'no-store' } });
}
