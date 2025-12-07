import init, { parse_sql } from "../../pkg/sql_parser.js";

let initialized = false;

self.onmessage = async (e) => {
  if (!initialized) {
    await init();
    initialized = true;
  }

  const result = parse_sql(e.data.sql);
  postMessage(result);
};