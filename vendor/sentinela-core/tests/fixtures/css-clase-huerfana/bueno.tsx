// La clase viaja por una constante: sin carriers, aparecería huérfana.
const clasesBoton = 'boton-nuevo';

export const Vista = () => <button className={`titulo ${clasesBoton}`}>Guardar</button>;
