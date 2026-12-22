# Base for every step that downloads from npm. Certificates in certs/*.pem are trusted as well
# (office proxies and antivirus programs re-sign HTTPS, see README).
FROM node:24-alpine AS npm
COPY certs/ /certs/
RUN find /certs -name '*.pem' -exec cat {} + > /ca.pem
ENV NODE_EXTRA_CA_CERTS=/ca.pem

FROM npm AS build
WORKDIR /app
COPY package.json package-lock.json ./
RUN npm ci
COPY . .
RUN BUILD_STANDALONE=1 npm run build

FROM node:24-alpine
WORKDIR /app
ENV NODE_ENV=production HOSTNAME=0.0.0.0 PORT=3000
COPY --from=build /app/.next/standalone ./
COPY --from=build /app/.next/static ./.next/static
COPY --from=build /app/public ./public
USER node
EXPOSE 3000
CMD ["node", "server.js"]
