import { addTodo } from "./todo.js";

const list = document.getElementById("list");
const form = document.getElementById("add");
const input = document.getElementById("title");
let todos = [];

function render() {
  list.innerHTML = "";
  for (const todo of todos) {
    const li = document.createElement("li");
    li.textContent = todo.title;
    list.appendChild(li);
  }
}

form.addEventListener("submit", (event) => {
  event.preventDefault();
  todos = addTodo(todos, input.value);
  input.value = "";
  render();
});
