import { PHASE_PRODUCTION_BUILD } from 'next/constants.js';
import { listFiles } from './scripts/files.mjs';

const config = {
  serverExternalPackages: ['ws'],
  output: process.env.BUILD_STANDALONE ? 'standalone' : undefined, // set in the Dockerfile
  async headers() {
    const keep = (value) => [{ key: 'Cache-Control', value }];
    return [
      { source: '/city/tiles/:file*', headers: keep('public, max-age=86400') }, // browsers without the worker below
      { source: '/city/:file*', has: [{ type: 'query', key: 'h' }], headers: keep('public, max-age=31536000, immutable') }, // public/sw.js asks with the file's fingerprint
      { source: '/start/:file*', headers: keep('public, max-age=2592000') }, // the video of the first page: give a new one a new name
      { source: '/sw.js', headers: keep('no-cache') },
    ];
  },
};

export default async function settings(phase) {
  if (phase === PHASE_PRODUCTION_BUILD) await listFiles();
  return config;
}
