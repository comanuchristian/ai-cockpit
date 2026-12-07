# AI-Cockpit Relay – ohne Abhängigkeiten, nur Node.
FROM node:22-alpine
WORKDIR /app
COPY server.mjs plans.mjs push.mjs ./
COPY public ./public
ENV PORT=8787 DATA_DIR=/data
# Datenordner muss dem Benutzer „node“ gehören, sonst kann der Relay nichts ablegen
RUN mkdir -p /data && chown node:node /data
VOLUME /data
EXPOSE 8787
USER node
HEALTHCHECK CMD wget -qO- http://127.0.0.1:8787/healthz || exit 1
CMD ["node", "server.mjs"]
