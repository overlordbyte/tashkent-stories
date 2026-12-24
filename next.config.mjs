/** Map tiles change only when the map is rebuilt, so browsers may keep them for a day. */
export default {
  serverExternalPackages: ['ws'],
  output: process.env.BUILD_STANDALONE ? 'standalone' : undefined, // set in the Dockerfile
  async headers() {
    return [{ source: '/city/tiles/:file*', headers: [{ key: 'Cache-Control', value: 'public, max-age=86400' }] }];
  },
};
