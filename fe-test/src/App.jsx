import './App.css';
import {useState} from "react";

const App = () => {
  const [query, setQuery] = useState("")

  const worker = new Worker(new URL("../worker/sql-parser.worker.js", import.meta.url));

  console.log(worker)

  worker.onmessage = (e) => {
    const ast = e.data
    setQuery(ast)
  };

  const onClick = () => {
    worker.postMessage({ sql: "SELECT * from messages" });
  }

  return (
    <div className="content">
      <button onClick={onClick}>set here</button>
      <h1>{query}</h1>
    </div>
  );
};

export default App;
