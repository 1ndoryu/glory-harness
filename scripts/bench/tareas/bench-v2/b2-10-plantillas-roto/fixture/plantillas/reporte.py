from .motor import render


def saludar(nombre):
    return render('Hola {{nombre}}', {'nombre': nombre})
