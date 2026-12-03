# AI-Cockpit Relay – ohne Abhängigkeiten, nur Node.
FROM node:22-alpine
WORKDIR /app
COPY server.mjs ./
COPY public ./public
ENV PORT=8787 DATA_DIR=/data
VOLUME /data
EXPOSE 8787
USER node
HEALTHCHECK CMD wget -qO- http://127.0.0.1:8787/healthz || exit 1
CMD ["node", "server.mjs"]
