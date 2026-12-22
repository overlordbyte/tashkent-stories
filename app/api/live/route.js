export const dynamic = 'force-dynamic';

/** Where the browser finds the real-time service (live/server.mjs). Works without a database too. */
export function GET() {
  return Response.json({ url: process.env.LIVE_URL || null, port: Number(process.env.LIVE_PORT) || 3001 }, { headers: { 'Cache-Control': 'no-store' } });
}
